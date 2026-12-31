"""Puts the weights of a FastEnhancer student in the layout that faster-enhancer.c's converter reads.
python students.py <fastenhancer_m_spec.onnx> <student.onnx> <out.onnx>"""
import sys
import numpy as np, onnx
from onnx import numpy_helper as nh
ref, new = onnx.load(sys.argv[1]), onnx.load(sys.argv[2])
KINDS = ("Conv", "ConvTranspose", "MatMul", "Gemm", "GRU", "Add")
def layers(m):
    known = {i.name: nh.to_array(i) for i in m.graph.initializer}
    for n in m.graph.node:
        w = [i for i in n.input if i in known and known[i].ndim and max(known[i].shape) > 8]
        if n.op_type in KINDS and w:
            flag = {a.name: a.f if a.type == 1 else a.i for a in n.attribute}
            assert flag.get("alpha", 1) == 1 and flag.get("beta", 1) == 1
            yield n.op_type, [(i, known[i]) for i in w], flag.get("transB", 0)
a, b = list(layers(ref)), list(layers(new))
assert [x[0] for x in a] == [x[0] for x in b], "different design"
put = {}
for (kind, old, t0), (_, now, t1) in zip(a, b):
    for (name, x), (_, y) in zip(old, now):
        if kind == "Gemm" and y.ndim == 2 and t0 != t1:
            y = y.T
        assert x.shape == y.shape, (name, x.shape, y.shape)
        put[name] = y
put["dec_post.2.bias"] = next(nh.to_array(i) for i in new.graph.initializer if i.name.endswith("dec_post.2.bias"))
for i in ref.graph.initializer:
    if i.name in put:
        i.CopyFrom(nh.from_array(np.ascontiguousarray(put[i.name], dtype=np.float32), i.name))
onnx.save(ref, sys.argv[3])
print(len(put), "tensors")
