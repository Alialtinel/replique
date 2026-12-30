"""Score exact bilingual token groups from blind labels and a local Réplique run."""
import argparse
import hashlib
import json
import math
import re
import unicodedata
from collections import Counter, defaultdict
from pathlib import Path

READINGS = ("grammar", "expressions")
KINDS = ("vocabulary", "grammar", "idiom")
SLICES = ("all", *KINDS, "multiword")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def load(path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def plan_digest(path):
    return hashlib.sha256(json.dumps(load(path), sort_keys=True).encode()).hexdigest()


def tokens(text):
    return re.findall(r"[^\W_]+", text)


def plan(manifest, split):
    """Check all release metadata before selecting *only* the requested split."""
    titles, films, releases, selected = {}, {}, set(), {}
    for row in manifest:
        film, release, bucket = row["film"], row["release"], row["split"]
        for field in ("film", "title", "genre", "release", "edition"):
            require(isinstance(row[field], str) and row[field].strip(), f"missing {field}")
        require(re.fullmatch(r"[a-zA-Z0-9_-]+", film), "use a short film ID")
        require(row["translator"] is None or isinstance(row["translator"], str), "translator")
        require(re.fullmatch(r"[a-z0-9][a-z0-9_-]*", release) and release not in releases,
                "invalid or duplicate release")
        releases.add(release)
        require(bucket in ("dev", "test"), "unknown split")
        title = " ".join(unicodedata.normalize("NFKC", row["title"]).casefold().split())
        require(titles.setdefault(title, (film, bucket)) == (film, bucket)
                and films.setdefault(film.casefold(), bucket) == bucket, "film identity or split conflict")
        sample, overlap = row["sample"], row["overlap"]
        for ids in (sample, overlap):
            require(isinstance(ids, list) and ids and all(type(i) is int and i > 0 for i in ids)
                    and len(ids) == len(set(ids)), "invalid or duplicate cue IDs")
        require(set(overlap) <= set(sample), "overlap outside sample")
        if bucket == split:
            selected[release] = row
    require(set(films.values()) == {"dev", "test"}, "reserve separate dev and test films")
    return selected


def index(rows, selected, subset="sample"):
    expected = {(release, cue) for release, row in selected.items() for cue in row[subset]}
    results = {}
    for row in rows:
        key = row["release"], row["cue"]
        require(type(key[1]) is int and key in expected and key not in results,
                f"duplicate or unexpected case {key}")
        require(isinstance(row["en"], str) and isinstance(row["fr"], str), f"text missing {key}")
        results[key] = row
    require(results.keys() == expected, f"missing cases {expected - results.keys()}")
    return results


def positions(raw, sizes, empty=False):
    require(isinstance(raw, list) and len(raw) == 2, "need EN and FR positions")
    for side, size in zip(raw, sizes):
        require(isinstance(side, list) and (side or empty)
                and all(type(i) is int and 0 <= i < size for i in side)
                and sorted(set(side)) == side, "invalid, repeated or unsorted token position")
    return tuple(map(tuple, raw))


def multi(pair):
    return any(len(side) > 1 for side in pair)


def cells(pair):
    return {(side, i) for side, indices in enumerate(pair) for i in indices}


def labels(row, reading, sizes):
    data = row[reading]
    targets = {}
    reserved, covered = set(), set()
    require(isinstance(data["groups"], list), "groups must be a list")
    for kind, primary, *others in data["groups"]:
        require(kind in KINDS, "unknown group category")
        main = positions(primary, sizes)
        options = frozenset(positions(p, sizes) for p in (primary, *others))
        require(len(options) == len(others) + 1 and all(multi(p) == multi(main) for p in options),
                "duplicate alternative or mixed multiword status")
        space = set().union(*(cells(p) for p in options))
        require(not reserved.intersection(space), "overlap across targets")
        reserved.update(space)
        covered.update(cells(main))
        targets[main] = (kind, options)
    omitted = cells(positions(data["omit"], sizes, empty=True))
    require(not covered.intersection(omitted) and len(covered | omitted) == sum(sizes),
            "account for every position once in primary groups or omit")
    return targets


def sizes_for(*rows):
    require(len({(r["en"], r["fr"]) for r in rows}) == 1, "cue text changed")
    return [len(tokens(rows[0][lang])) for lang in ("en", "fr")]


def ratio(n, d):
    return n / d if d else None


def agreement(a, b):
    report, disputes = {}, set()
    for reading in READINGS:
        left = right = shared = 0
        differences = []
        for key in a.keys() - b.keys():
            labels(a[key], reading, sizes_for(a[key]))
        for key in b:
            sizes = sizes_for(a[key], b[key])
            x, y = (labels(row, reading, sizes) for row in (a[key], b[key]))
            left += len(x)
            right += len(y)
            shared += len(x.keys() & y.keys())
            if x != y:
                differences.append(key)
                disputes.add(key)
        report[reading] = dict(overlap=len(b), first=left, second=right, shared=shared,
                               exact_f1=ratio(2 * shared, left + right), disputes=differences)
    return report, disputes


def predictions(row, sizes):
    def groups(name):
        raw = row[name]
        require(isinstance(raw, list), f"{name} must be a list")
        result = {positions(p, sizes) for p in raw}
        require(len(result) == len(raw), f"duplicate {name}")
        return result

    shown, proposed = groups("links"), groups("proposals")
    require(sum(len(cells(p)) for p in shown) == len(set().union(*map(cells, shown))),
            "overlapping display groups")
    return shown, proposed


def count(table, targets, shown, proposed):
    # Reserve alternatives within one target. No prediction can earn two hits.
    for name in SLICES:
        counts = table[name]
        eligible = [options for main, (kind, options) in targets.items()
                    if name in ("all", kind) or (name == "multiword" and multi(main))]
        for options in eligible:
            counts["gold"] += 1
            counts["proposed"] += bool(options & proposed)
            counts["tp"] += bool(options & shown)
        if name in KINDS:
            # There is no system-predicted semantic category. Attribute errors
            # touching this category to it, including wrong boundaries.
            scope = set().union(*(cells(p) for options in eligible for p in options))
            displayed = {p for p in shown if cells(p) & scope}
        elif name == "multiword":
            displayed = {p for p in shown if multi(p)}
        else:
            displayed = shown
        counts["displayed"] += len(displayed)
        require(counts["tp"] <= counts["displayed"], "hit outside precision denominator")


def metrics(c):
    gold, shown, tp = c["gold"], c["displayed"], c["tp"]
    return dict(gold=gold, displayed=shown, tp=tp, fp=shown-tp, fn=gold-tp,
                precision=ratio(tp, shown), recall=ratio(tp, gold), f1=ratio(2*tp, shown+gold),
                proposed_gold=c["proposed"], proposal_recall=ratio(c["proposed"], gold))


def score(selected, first, second, gold, predictions_by_case):
    review, disputes = agreement(first, second)
    def table():
        return {name: Counter() for name in SLICES}

    results = {}
    for reading in READINGS:
        films, pooled = defaultdict(table), table()
        for key, row in gold.items():
            run = predictions_by_case[key]
            sizes = sizes_for(row, first[key], run)
            targets = labels(row, reading, sizes)
            previous = labels(first[key], reading, sizes)
            if key in disputes or targets != previous:
                require(isinstance(row.get("decision"), str) and row["decision"].strip(),
                        f"missing adjudication for {key}")
            shown, proposed = predictions(run, sizes)
            film = selected[key[0]]["film"]
            count(films[film], targets, shown, proposed)
            count(pooled, targets, shown, proposed)
        results[reading] = {
            "films": {f: {s: metrics(c) for s, c in t.items()} for f, t in films.items()},
            "pooled": {s: metrics(c) for s, c in pooled.items()},
        }
    return {"agreement": review, "scores": results}


def evaluate(folder, split, run_path):
    manifest = folder / "manifest.json"
    selected = plan(load(manifest), split)
    a, b = (load(folder / split / f"{name}.json") for name in ("first", "second"))
    require(a["reviewer"].strip() and b["reviewer"].strip()
            and a["reviewer"].strip().casefold() != b["reviewer"].strip().casefold(),
            "need two distinct reviewer IDs")
    first = index(a["cases"], selected)
    second = index(b["cases"], selected, "overlap")
    if run_path is None:
        return agreement(first, second)[0]
    run = load(run_path)
    require(run["manifest_sha256"] == plan_digest(manifest) and run["split"] == split,
            "different manifest or split")
    require(run["timing"].keys() == selected.keys(), "missing or extra release timings")
    for timing in run["timing"].values():
        if run["mode"] != "synthetic":
            require(timing["local_ass_s"] is not None, "missing local time")
        for stage in ("local_ass_s", "download_s", "translation_s"):
            value = timing[stage]
            require(value is None or (type(value) in (float, int) and math.isfinite(value)
                                      and value >= 0), "invalid elapsed time")
    gold = index(load(folder / split / "gold.json"), selected)
    result = score(selected, first, second, gold, index(run.pop("cases"), selected))
    return {"run": run, **result}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("run", nargs="?", type=Path, help="omit for reviewer agreement only")
    parser.add_argument("--freeze", action="store_true", help="validate and print manifest digest")
    parser.add_argument("--split", choices=("dev", "test"), default="dev")
    args = parser.parse_args()
    try:
        if args.freeze:
            path = args.folder / "manifest.json"
            plan(load(path), args.split)
            print(plan_digest(path))
            raise SystemExit(0)
        print(json.dumps(evaluate(args.folder, args.split, args.run), indent=2, allow_nan=False))
    except (OSError, KeyError, TypeError, ValueError) as error:
        parser.error(str(error))
