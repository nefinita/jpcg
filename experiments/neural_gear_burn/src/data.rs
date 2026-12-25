use anyhow::{Context, Result, anyhow, bail};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DatasetMetadata {
    schema: u32,
    arrays: BTreeMap<String, ArrayMetadata>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ArrayMetadata {
    shape: Vec<usize>,
    dtype: String,
    file: PathBuf,
}

#[derive(Debug, Clone)]
pub enum ArrayData {
    F32(Vec<f32>),
    F64(Vec<f64>),
    I64(Vec<i64>),
    U8(Vec<u8>),
}

#[derive(Debug, Clone)]
pub struct Array {
    pub shape: Vec<usize>,
    pub data: ArrayData,
}

impl Array {
    pub fn f32(&self, name: &str) -> Result<&[f32]> {
        match &self.data {
            ArrayData::F32(values) => Ok(values),
            _ => bail!("数组 {name} 不是 float32"),
        }
    }
    pub fn f64(&self, name: &str) -> Result<&[f64]> {
        match &self.data {
            ArrayData::F64(values) => Ok(values),
            _ => bail!("数组 {name} 不是 float64"),
        }
    }
    pub fn i64(&self, name: &str) -> Result<&[i64]> {
        match &self.data {
            ArrayData::I64(values) => Ok(values),
            _ => bail!("数组 {name} 不是 int64"),
        }
    }
    pub fn u8(&self, name: &str) -> Result<&[u8]> {
        match &self.data {
            ArrayData::U8(values) => Ok(values),
            _ => bail!("数组 {name} 不是 uint8"),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreparedManifest {
    pub schema: u32,
    pub source_manifest: String,
    pub split_seed: u64,
    pub split_unit: String,
    #[serde(default)]
    pub rotation_fingerprint: String,
    #[serde(default)]
    pub objective: String,
    #[serde(default)]
    pub objective_samples: u32,
    #[serde(default)]
    pub objective_seed: Option<u64>,
    pub problem_ids: Vec<String>,
    pub splits: BTreeMap<String, Vec<String>>,
    pub requests: Vec<PathBuf>,
    pub instances: Vec<PathBuf>,
}

#[derive(Debug)]
pub struct Dataset {
    pub arrays: BTreeMap<String, Array>,
    pub manifest: PreparedManifest,
    pub root: PathBuf,
}

impl Dataset {
    pub fn load(root: &Path) -> Result<Self> {
        let metadata_path = root.join("dataset.json");
        let raw = fs::read_to_string(&metadata_path)
            .with_context(|| format!("读取 {}", metadata_path.display()))?;
        let metadata: DatasetMetadata = serde_json::from_str(&raw)
            .with_context(|| format!("解析 {}", metadata_path.display()))?;
        if metadata.schema != 1 {
            bail!("不支持的 Burn 数据 schema: {}", metadata.schema);
        }
        let mut arrays = BTreeMap::new();
        for (name, item) in metadata.arrays {
            if item.file.is_absolute() || item.file.components().count() != 1 {
                bail!("数组 {name} 文件必须是数据目录内的普通文件");
            }
            let length = item
                .shape
                .iter()
                .try_fold(1usize, |a, b| a.checked_mul(*b))
                .ok_or_else(|| anyhow!("数组 {name} 形状溢出"))?;
            let path = root.join(&item.file);
            let bytes = fs::read(&path).with_context(|| format!("读取 {}", path.display()))?;
            let element_bytes = match item.dtype.as_str() {
                "float32" | "int32" | "uint32" => 4,
                "float64" | "int64" | "uint64" => 8,
                "uint8" | "int8" | "bool" => 1,
                other => bail!("数组 {name}  dtype 不支持: {other}"),
            };
            if bytes.len()
                != length
                    .checked_mul(element_bytes)
                    .ok_or_else(|| anyhow!("数组 {name} 字节长度溢出"))?
            {
                bail!("数组 {name} 文件长度与 shape/dtype 不一致");
            }
            let data = match item.dtype.as_str() {
                "float32" => ArrayData::F32(
                    bytes
                        .chunks_exact(4)
                        .map(|v| f32::from_le_bytes([v[0], v[1], v[2], v[3]]))
                        .collect(),
                ),
                "float64" => ArrayData::F64(
                    bytes
                        .chunks_exact(8)
                        .map(|v| {
                            f64::from_le_bytes([v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7]])
                        })
                        .collect(),
                ),
                "int64" => ArrayData::I64(
                    bytes
                        .chunks_exact(8)
                        .map(|v| {
                            i64::from_le_bytes([v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7]])
                        })
                        .collect(),
                ),
                "uint8" => ArrayData::U8(bytes),
                other => bail!("数组 {name} 当前未实现 dtype: {other}"),
            };
            arrays.insert(
                name,
                Array {
                    shape: item.shape,
                    data,
                },
            );
        }
        let manifest_path = root
            .parent()
            .ok_or_else(|| anyhow!("Burn 数据目录缺少父目录"))?
            .join("prepared_manifest.json");
        let raw = fs::read_to_string(&manifest_path)
            .with_context(|| format!("读取 {}", manifest_path.display()))?;
        let manifest: PreparedManifest = serde_json::from_str(&raw)
            .with_context(|| format!("解析 {}", manifest_path.display()))?;
        if manifest.schema != 1 || manifest.split_unit != "problem_id" {
            bail!("训练/验证/测试必须按 problem_id 划分");
        }
        let dataset = Self {
            arrays,
            manifest,
            root: root.to_path_buf(),
        };
        dataset.validate()?;
        Ok(dataset)
    }

    pub fn array(&self, name: &str) -> Result<&Array> {
        self.arrays
            .get(name)
            .ok_or_else(|| anyhow!("缺少数组 {name}"))
    }

    fn validate(&self) -> Result<()> {
        let numeric = self.array("numeric")?;
        if numeric.shape.len() != 4 || numeric.shape[1] != 12 {
            bail!("numeric 必须为 [N,12,K,D]");
        }
        let n = numeric.shape[0];
        let k = numeric.shape[2];
        if n == 0
            || k == 0
            || self.manifest.problem_ids.len() != n
            || self.manifest.requests.len() != n
            || self.manifest.instances.len() != n
        {
            bail!("问题数与元数据不一致");
        }
        let required = [
            ("pool_mask", vec![n, 12, k]),
            ("condition", self.array("condition")?.shape.clone()),
            ("solutions", self.array("solutions")?.shape.clone()),
            ("solution_mask", self.array("solution_mask")?.shape.clone()),
            ("scores", self.array("scores")?.shape.clone()),
            ("tie_break_damages", self.array("scores")?.shape.clone()),
            ("best_scores", vec![n]),
            ("best_tie_break_damages", vec![n]),
            ("best_solutions", vec![n, 12]),
            ("fixed_solutions", vec![n, 12]),
            ("fixed_mask", vec![n, 12]),
            ("raw_stats", vec![n, 12, k, 16]),
            (
                "set_membership",
                self.array("set_membership")?.shape.clone(),
            ),
            (
                "required_set_counts",
                self.array("required_set_counts")?.shape.clone(),
            ),
            ("fixed_stats", vec![n, 16]),
            ("jiasu_min", vec![n, 1]),
            ("jiasu_is_additive", vec![n]),
            ("splits", vec![n]),
        ];
        for (name, expected) in required {
            let actual = &self.array(name)?.shape;
            if actual != &expected {
                bail!("数组 {name} 形状为 {actual:?}，预期 {expected:?}");
            }
        }
        for index in self.array("splits")?.i64("splits")? {
            if !(0..=2).contains(index) {
                bail!("split 必须为 0/1/2");
            }
        }
        Ok(())
    }

    pub fn indices(&self, split: i64) -> Result<Vec<usize>> {
        Ok(self
            .array("splits")?
            .i64("splits")?
            .iter()
            .enumerate()
            .filter_map(|(index, value)| (*value == split).then_some(index))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_dtype() -> Result<()> {
        let metadata: DatasetMetadata = serde_json::from_str(
            r#"{"schema":1,"arrays":{"x":{"shape":[1],"dtype":"float16","file":"x.bin"}}}"#,
        )?;
        assert_eq!(
            metadata.arrays.get("x").map(|v| v.dtype.as_str()),
            Some("float16")
        );
        Ok(())
    }
}
