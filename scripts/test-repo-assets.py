import runpy
import unittest
from pathlib import Path

check = runpy.run_path(str(Path(__file__).with_name("check-repo-assets.py")))["violation"]


class RepoAssetsTests(unittest.TestCase):
    def test_legacy_and_app_paths(self):
        for name in ("data/skill-shots/无方/技能/银光照雪.PNG",
                     "examples/jpcg_mowen/data/skill-shots/莫问/宫.jpg",
                     "data/skill-shots/demo.weBp"):
            self.assertIsNotNone(check(name, 1))

    def test_metadata_and_ui_assets(self):
        self.assertIsNone(check("data/skill-shots/mowen-final.json", 1024))
        self.assertIsNone(check("assets/ui.png", 2 * 1024 * 1024))

    def test_large_files_anywhere(self):
        self.assertIsNotNone(check("model.bin", 2 * 1024 * 1024 + 1))


if __name__ == "__main__":
    unittest.main()
