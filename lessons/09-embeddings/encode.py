"""Optional regeneration of the lesson's small, offline input files."""
import argparse
import hashlib
import json
from pathlib import Path
from time import perf_counter

import numpy as np
import onnxruntime as ort
from tokenizers import Tokenizer

SHA256 = {
    "model.onnx": "beb17c2e9520155f7da7bb94a1fb8e74f5e528acdbd8f4415854c99a3d84f429",
    "tokenizer.json": "bf1b59b7b11c95f194f51708d918eea378e09d05f84c0e1656dc5180e8117088",
}
PAIRS = [
    ("get out", "sors"),
    ("i get it", "je comprends"),
    ("get ready", "prépare toi"),
    ("get some milk", "achète du lait"),
    ("i miss you", "tu me manques"),
    ("i do not know", "je ne sais pas"),
]


def encode(source, destination):
    for name, digest in SHA256.items():
        with (source / name).open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != digest:
                raise ValueError(f"Unexpected {name} revision. See README.md.")
    start = perf_counter()
    tokenizer = Tokenizer.from_file(str(source / "tokenizer.json"))
    tokenizer.enable_padding(pad_id=0, pad_token="[PAD]")
    options = ort.SessionOptions()
    options.intra_op_num_threads = 4
    options.inter_op_num_threads = 1
    model = ort.InferenceSession(str(source / "model.onnx"), options,
                                 providers=["CPUExecutionProvider"])
    ready = perf_counter()
    # Separate sequences prevent cross-language context leaking in at inference.
    words = [line.split() for pair in PAIRS for line in pair]
    batch = tokenizer.encode_batch(words, is_pretokenized=True)
    inputs = {
        "input_ids": np.array([e.ids for e in batch], dtype=np.int64),
        "attention_mask": np.array([e.attention_mask for e in batch], dtype=np.int64),
    }
    states = model.run(None, inputs)[0]
    elapsed = perf_counter() - ready
    if states.shape != (*inputs["input_ids"].shape, 768) or not np.isfinite(states).all():
        raise ValueError("Unexpected output tensor")
    info = [dict(words=w, pieces=e.tokens, word_ids=e.word_ids, mask=e.attention_mask)
            for w, e in zip(words, batch)]
    destination.mkdir(parents=True, exist_ok=True)
    (destination / "tokens.json").write_text(
        json.dumps(info, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    np.savez_compressed(destination / "states.npz", states=states)
    print(f"CPU, four threads. Initialization {ready-start:.3f} s. "
          f"First batch {elapsed:.3f} s. Shape {states.shape}. {states.nbytes} bytes.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("artifacts", type=Path, help="Local model and tokenizer directory")
    parser.add_argument("--out", type=Path, default=Path(__file__).resolve().parent)
    args = parser.parse_args()
    encode(args.artifacts, args.out)
