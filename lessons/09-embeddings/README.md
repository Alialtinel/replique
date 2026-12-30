# 09 · Contextual embeddings

Open [the five-page lesson](09.pdf) and then [the executed notebook](09.ipynb). The lab compares four uses of *get*, checks how WordPiece handles *comprends*, and examines misleading nearest neighbors in English and French.

## Run offline

Keep `tokens.json` and `states.npz` beside the notebook. Use a Python 3 Jupyter kernel with NumPy and run from this directory. The archive contains only a numeric array, loaded with pickle disabled. No model or service is required. Run `pdflatex -no-shell-escape 09.tex` twice with a full TeX Live installation to rebuild the PDF.

## Optional regeneration

[The pinned model repository](https://huggingface.co/cstr/awesome-align-onnx-int8/tree/e803a2f501474044099b539160aaca461976ecd0) lists the quantized ONNX export under Apache-2.0. The model weights are excluded. Download `model.onnx` and `tokenizer.json` from that revision into a separate directory. The script checks the exact file digests before loading them.

```sh
python -m pip install numpy tokenizers==0.21.4 onnxruntime==1.28.0
python encode.py /path/to/artifacts --out regenerated
```

Regeneration uses Python 3.11 or later. Each of six original sentence pairs is supplied as two independent lists of lowercased words with punctuation removed. No user media is involved. CPU inference returns 12 × 7 × 768 contextual coordinates, including masked positions. The notebook averages pieces before normalizing each word. These are exploratory cosine similarities, distinct from the alignment algorithm of [Dou and Neubig (2021)](https://aclanthology.org/2021.eacl-main.181/).

The model file is 149,709,873 bytes. One four-thread CPU run took 0.455 s to initialize and 0.035 s for the first batch including tokenization. The tensor uses 258,048 bytes uncompressed. The timings exclude file verification, Python startup and writing outputs. Hardware and runtime versions can affect values and latency. These figures do not establish full-film runtime or accuracy.
