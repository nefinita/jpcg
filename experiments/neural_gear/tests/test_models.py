import unittest

import torch

from neural_gear.models import (
    GearTransformer,
    diffusion_schedule,
    generate,
    generate_candidates,
    masked_cross_entropy,
    recovery_probability,
    training_loss,
)


class ModelTests(unittest.TestCase):
    def setUp(self):
        torch.manual_seed(7)
        self.numeric = torch.randn(2, 12, 4, 6)
        self.pool = torch.ones(2, 12, 4, dtype=torch.bool)
        self.pool[:, :, 3] = False
        self.condition = torch.randn(2, 5)
        self.target = torch.randint(0, 3, (2, 12))

    def model(self, mode):
        return GearTransformer(6, 5, 4, mode, hidden_dim=16, layers=1, heads=4, diffusion_steps=16)

    def test_all_training_objectives_are_finite(self):
        for mode in ["direct", "autoregressive", "diffusion"]:
            with self.subTest(mode=mode):
                loss = training_loss(self.model(mode), {
                    "numeric": self.numeric,
                    "pool_mask": self.pool,
                    "condition": self.condition,
                    "target": self.target,
                })
                self.assertTrue(torch.isfinite(loss))
                loss.backward()

    def test_invisible_target_changes_do_not_change_logits(self):
        model = self.model("diffusion").eval()
        visible = torch.zeros(2, 12, dtype=torch.bool)
        visible[:, 2] = True
        first = model(self.numeric, self.pool, self.condition, self.target, visible)
        changed = self.target.clone()
        changed[:, 5] = (changed[:, 5] + 1) % 3
        second = model(self.numeric, self.pool, self.condition, changed, visible)
        torch.testing.assert_close(first, second)

    def test_generation_never_selects_padding(self):
        cases = [("direct", 1, "d3pm"), ("autoregressive", 1, "d3pm")]
        cases += [("diffusion", steps, sampler) for steps in [4, 8, 16] for sampler in ["d3pm", "confidence"]]
        for mode, steps, sampler in cases:
            with self.subTest(mode=mode, steps=steps, sampler=sampler):
                prediction = generate(self.model(mode), self.numeric, self.pool, self.condition, steps=steps, sampler=sampler)
                self.assertEqual(prediction.shape, (2, 12))
                selected = prediction.max(dim=-1).values
                self.assertTrue(bool((selected < 3).all()))

    def test_masked_loss_is_normalized_per_example(self):
        probabilities = torch.tensor([
            [[0.8, 0.2], [0.4, 0.6]],
            [[0.7, 0.3], [0.1, 0.9]],
        ])
        logits = probabilities.log().unsqueeze(1).expand(2, 12, 2, 2).reshape(2, 24, 2)
        target = torch.tensor([[0, 1], [1, 0]]).repeat(1, 12)
        masked = torch.zeros(2, 24, dtype=torch.bool)
        masked[0, :2] = True
        masked[1, 0] = True
        expected = ((-probabilities[0, 0, 0].log() - probabilities[0, 1, 1].log()) / 2 - probabilities[1, 0, 1].log()) / 2
        torch.testing.assert_close(masked_cross_entropy(logits, target, masked), expected)
        self.assertEqual(float(masked_cross_entropy(logits, target, torch.zeros_like(masked))), 0.0)

    def test_diffusion_jump_schedule_and_recovery_probability(self):
        self.assertEqual(diffusion_schedule(32, 4), [(32, 24), (24, 16), (16, 8), (8, 0)])
        self.assertAlmostEqual(recovery_probability(32, 24, 32), 1 / 4)
        self.assertAlmostEqual(recovery_probability(24, 16, 32), 1 / 3)
        self.assertEqual(recovery_probability(8, 0, 32), 1.0)
        with self.assertRaises(ValueError):
            diffusion_schedule(8, 16)

    def test_d3pm_generation_is_reproducible(self):
        model = self.model("diffusion")
        torch.manual_seed(123)
        first = generate(model, self.numeric, self.pool, self.condition, steps=8)
        torch.manual_seed(123)
        second = generate(model, self.numeric, self.pool, self.condition, steps=8)
        torch.testing.assert_close(first, second)

    def test_candidate_generation_uses_candidate_dimension(self):
        for mode in ["direct", "autoregressive", "diffusion"]:
            with self.subTest(mode=mode):
                predictions = generate_candidates(
                    self.model(mode), self.numeric, self.pool, self.condition, samples=5, steps=8
                )
                self.assertEqual(predictions.shape, (2, 5, 12))
                self.assertTrue(bool((predictions < 3).all()))


if __name__ == "__main__":
    unittest.main()
