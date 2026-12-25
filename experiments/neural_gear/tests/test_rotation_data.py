from __future__ import annotations

import copy
import random
import unittest

from neural_gear.data import _condition_view
from neural_gear.rotation import problem_request


class RotationDataTests(unittest.TestCase):
    def request(self):
        return {
            "loadout": {
                "school": "mowen", "choices": [
                    {"slot": slot, "source": "mingjian", "tier": "upgraded", "variant": 0}
                    for slot in ["tou", "yi", "yao", "shou", "ku", "xie", "wuqi", "anqi", "xianglian", "yaozhui", "jie1", "jie2"]
                ],
            },
            "config": {
                "player": {"jichu_gongji": 7956},
                "hostile": {"neigong_fangyu": 974, "target_hp": 73014, "max_hp": 73014, "current_hp": 73014},
            },
            "objective": {
                "kind": "timeline", "metric": "kill_probability",
                "request": {
                    "skills": [{"skill_id": 14064}], "combat": {"form": []},
                    "actions": [{"kind": "flag", "flag": "start"}],
                    "samples": 50_000, "seed": 12_345,
                    "hostile": {"neigong_fangyu": 974, "target_hp": 73014, "max_hp": 73014, "current_hp": 73014},
                },
            },
            "constraints": {},
        }

    def test_condition_excludes_derived_player_and_frozen_rotation(self):
        view = _condition_view(self.request())
        self.assertNotIn("player", view["config"])
        self.assertNotIn("request", view["objective"])
        self.assertEqual(view["objective"]["samples"], 50_000)

    def test_problem_variation_is_deterministic_and_preserves_snapshot(self):
        base = self.request()
        first = problem_request(base, 2, random.Random(42))
        second = problem_request(base, 2, random.Random(42))
        self.assertEqual(first, second)
        self.assertEqual(len(first["constraints"]["locked"]), 6)
        self.assertEqual(first["objective"]["request"]["skills"], base["objective"]["request"]["skills"])
        self.assertEqual(first["objective"]["request"]["combat"], base["objective"]["request"]["combat"])
        hp = first["config"]["hostile"]["target_hp"]
        self.assertEqual(first["objective"]["request"]["hostile"]["target_hp"], hp)
        self.assertEqual(base["config"]["hostile"]["target_hp"], 73_014)

    def test_problem_rejects_unfrozen_or_wrong_sampling_request(self):
        for mutate in [
            lambda request: request["objective"]["request"].update(skills=[]),
            lambda request: request["objective"]["request"].update(samples=1000),
        ]:
            with self.subTest(mutate=mutate):
                request = copy.deepcopy(self.request())
                mutate(request)
                with self.assertRaises(ValueError):
                    problem_request(request, 0, random.Random(42))


if __name__ == "__main__":
    unittest.main()
