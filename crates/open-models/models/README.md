# FastEnhancer, 48 kHz

From [aask1357/fastenhancer](https://github.com/aask1357/fastenhancer), release `onnx-48khz-v1`, unmodified.
The code is MIT, see `LICENSE`. **About the weights, the authors say that some training data is non-commercial, and that
commercial use is at the user's own risk.** That reaches everything below.

| File | SHA-256 |
|---|---|
| fastenhancer_m.onnx | c7da800810b583f4734d757c6e14d235f3eec81476121b595743e5866b66efa2 |
| fastenhancer_s.onnx | f04ece2beed330da367264c54cedded62f65a117fbde5c005d3a88fc796d0ba3 |

`fastenhancer_s.onnx` is only for processors without AVX2, so it has no `.q8`.

# Tono 9

From [melser/fastenhancer-students-onnx](https://huggingface.co/melser/fastenhancer-students-onnx) (trained by
[nglmercer](https://github.com/nglmercer)), unmodified. MIT. FastEnhancer's design, taught by Inworld Voice Isolator
(Apache-2.0, see `LICENSE-voice-isolator`).

`medium_v9.onnx` is `medium-speech-v9` from the same page and author, with the same terms. It is a candidate under
evaluation.

| File | SHA-256 |
|---|---|
| tono9.onnx | 6719406c2cf523446a444d626dd18c16aa0a6ee699849122b991ee9b911f70c8 |
| medium_v9.onnx | 215aa4308321ffb2d5beb08320df4e6b2570033dd9b52b7f80fd666d812da315 |

# For faster-enhancer.c

The same weights as 8-bit numbers, made with the tools of
[faster-enhancer.c](https://github.com/kdrkdrkdr/faster-enhancer.c): `onnx_to_bin.py`, then `quantize_bin.py`. For Tono 9 and
Medium v9, `../faster-enhancer/students.py` goes first. `fastenhancer_m.q8` is identical to the published `fe.q8`.

| File | SHA-256 |
|---|---|
| fastenhancer_m.q8 | d6f98e186bee6ed655b52a2edf5f707ccf761c755bb69de8de7f68cad42d7837 |
| tono9.q8 | 729a96d381e4cfad1ae802d31e5bb3949c78cf36545c215f0d0cba58cf95da4d |
| medium_v9.q8 | 22805ef3518214cd8d6b14b5d7f265f7e7c3c838f8c4ca52acffec5b8ee4db05 |
