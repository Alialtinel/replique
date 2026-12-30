import copy
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import benchmark as b

BASE = Path(__file__).parent / "example"
DEV = BASE / "dev"


class BenchmarkTests(unittest.TestCase):
    def setUp(self):
        self.manifest = b.load(BASE / "manifest.json")
        self.selected = b.plan(self.manifest, "dev")
        self.gold = b.load(DEV / "gold.json")
        self.run = b.load(DEV / "run.json")["cases"]

    def test_exact_metrics_and_agreement(self):
        result = b.evaluate(BASE, "dev", DEV / "run.json")
        self.assertEqual(result["agreement"]["grammar"]["exact_f1"], 6/7)
        self.assertEqual(result["agreement"]["expressions"]["disputes"], [])
        detail = result["scores"]["grammar"]
        self.assertEqual(detail["films"]["B"]["all"]["tp"], 0)
        self.assertIsNone(detail["films"]["B"]["idiom"]["f1"])
        pooled = detail["pooled"]
        self.assertEqual(pooled["all"]["precision"], 4/5)
        self.assertEqual(pooled["all"]["recall"], 4/7)
        self.assertEqual(pooled["all"]["f1"], 2/3)
        self.assertEqual(pooled["all"]["proposal_recall"], 6/7)
        self.assertEqual(pooled["multiword"]["recall"], 3/4)
        self.assertEqual(pooled["idiom"]["tp"], 1)  # shorter accepted boundary
        self.assertEqual(result["scores"]["expressions"]["pooled"]["all"]["tp"], 1)

    def test_split_leakage_and_duplicates(self):
        for update in ({"film": "A"}, {"title": " INVENTED   a "}, {"release": "a1"},
                       {"sample": [1, 1]}, {"overlap": [2]}):
            manifest = copy.deepcopy(self.manifest)
            manifest[-1].update(update)
            with self.assertRaises(ValueError):
                b.plan(manifest, "dev")
        with self.assertRaises(ValueError):
            b.index(self.gold * 2, self.selected)
        with self.assertRaises(ValueError):
            b.index(self.gold[:1], self.selected)
        with self.assertRaises(ValueError):
            b.index(self.gold, b.plan(self.manifest, "test"))

    def test_manifest_binding_and_timing(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "run.json"
            run = b.load(DEV / "run.json")
            run["timing"]["a1"]["local_ass_s"] = -1
            path.write_text(json.dumps(run), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "elapsed time"):
                b.evaluate(BASE, "dev", path)
            run["manifest_sha256"] = "changed"
            path.write_text(json.dumps(run), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "manifest"):
                b.evaluate(BASE, "dev", path)

    def test_positions(self):
        self.assertEqual(b.tokens("don't n’ai ce_soir"), ["don", "t", "n", "ai", "ce", "soir"])
        for bad in ([-1], [True], [1.0], [1, 1], [1, 0], [2], []):
            with self.assertRaises(ValueError):
                b.positions([bad, [0]], [2, 2])

    def test_same_film_cuts_are_pooled(self):
        manifest = copy.deepcopy(self.manifest)
        manifest[1].update(film="A", title="Invented A")
        selected = b.plan(manifest, "dev")
        first, second = [b.index(b.load(DEV / name)["cases"], selected)
                         for name in ("first.json", "second.json")]
        result = b.score(selected, first, second, b.index(self.gold, selected),
                         b.index(self.run, selected))["scores"]["grammar"]
        self.assertEqual(result["films"], {"A": result["pooled"]})

    def test_incomplete_or_overlapping_labels(self):
        for omit in ([[], []], [[0, 1], []]):
            self.gold[1]["grammar"]["omit"] = omit
            with self.assertRaises(ValueError):
                b.labels(self.gold[1], "grammar", [3, 2])
        self.gold[0]["grammar"]["groups"][2].append([[3, 4], [1, 2, 4]])
        with self.assertRaises(ValueError):
            b.labels(self.gold[0], "grammar", [8, 9])

    def test_duplicate_predictions_and_unaligned_text(self):
        for key in ("links", "proposals"):
            case = copy.deepcopy(self.run[1])
            case[key] += case[key]
            with self.assertRaises(ValueError):
                b.predictions(case, [3, 2])
        with self.assertRaises(ValueError):
            b.sizes_for(self.run[0], self.gold[1])

    def test_dispute_needs_decision(self):
        del self.gold[0]["decision"]
        first, second = [b.index(b.load(DEV / name)["cases"], self.selected)
                         for name in ("first.json", "second.json")]
        with self.assertRaisesRegex(ValueError, "adjudication"):
            b.score(self.selected, first, second, b.index(self.gold, self.selected),
                    b.index(self.run, self.selected))

    def test_alternatives_and_empty_denominators(self):
        targets = b.labels(self.gold[0], "grammar", [8, 9])
        all_options = set().union(*(opts for _, opts in targets.values()))
        counts = {name: b.Counter() for name in b.SLICES}
        b.count(counts, targets, set(), all_options)
        metrics = b.metrics(counts["all"])
        self.assertEqual(metrics["proposal_recall"], 1)
        self.assertEqual(metrics["recall"], 0)
        self.assertIsNone(metrics["precision"])
        self.assertEqual(metrics["f1"], 0)

    @unittest.skipUnless(os.getenv("BENCH_CLI"), "set BENCH_CLI for a real CLI round trip")
    def test_cli_round_trip(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = Path(temp)
            shutil.copytree(BASE, folder, dirs_exist_ok=True)
            for case in self.gold:
                for lang in ("en", "fr"):
                    example = "English.srt" if lang == "en" else "French.srt"
                    source = BASE.parents[2] / "cli" / "examples" / example
                    lines = source.read_text(encoding="utf-8-sig").splitlines()
                    lines[2] = case[lang]
                    path = folder / "dev" / f"{case['release']}.{lang}.srt"
                    path.write_text("\n".join(lines), encoding="utf-8")
            output = folder / "run.json"
            blind = folder / "blank.json"
            mode = os.getenv("BENCH_MODE", "model")
            command = [sys.executable, BASE.parent / "run.py", folder,
                       b.plan_digest(folder / "manifest.json"), os.environ["BENCH_CLI"],
                       output, "--mode", mode, "--blind", blind]
            subprocess.run(command, check=True)
            self.assertNotIn("links", b.load(blind)[0])
            self.assertEqual(len(b.load(blind)), 2)
            result = b.evaluate(folder, "dev", output)
            self.assertGreater(result["run"]["timing"]["a1"]["local_ass_s"], 0)
            if mode != "model":
                self.assertEqual(result["scores"][mode]["films"]["A"]["all"]["recall"], 1)


if __name__ == "__main__":
    unittest.main()
