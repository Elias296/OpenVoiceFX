"""Train an original timbre model using procedural speech-like excitation."""
import math
from pathlib import Path

import numpy as np
import onnx
from onnx import TensorProto, helper, numpy_helper
import torch
from torch import nn
from torch.nn.functional import mse_loss

torch.manual_seed(48)
torch.set_num_threads(2)
RATE = 16000
FRAMES = 768
BATCH = 14
rng = np.random.default_rng(42)
time = np.arange(FRAMES) / RATE

def training_batch():
    waveforms = []
    for _ in range(BATCH):
        f0 = rng.uniform(78, 260)
        phase = 2 * math.pi * np.cumsum(f0 + rng.uniform(-20, 20) * np.sin(2 * math.pi * 6 * time)) / RATE
        formants = rng.uniform([230, 1050, 2280], [800, 2300, 3500])
        harmonics = np.arange(1, 21)
        hz = harmonics * f0
        resonances = np.exp(-0.5 * ((hz[:, None] - formants) / [180, 280, 400])**2).sum(axis=1)
        voice = (np.sin(harmonics[:, None] * phase) * ((0.3 + resonances) / harmonics)[:, None]).sum(axis=0)
        voice += rng.normal(0, 0.045, FRAMES)
        voice *= rng.uniform(0.08, 0.52) * (0.8 - 0.18 * np.cos(2 * math.pi * 3 * time))
        waveforms.append(voice)
    x = torch.tensor(np.asarray(waveforms), dtype=torch.float32).unsqueeze(1)
    kernel = torch.tensor([-0.07, -0.02, 0.02, 0.49, 0.77, 0.49, 0.02, -0.02, -0.07]).reshape(1,1,-1)
    shaped = torch.nn.functional.conv1d(x, kernel, padding=4)
    return x, torch.tanh(shaped * 2.4) * 0.76

class Graphite(nn.Module):
    def __init__(self):
        super().__init__()
        self.in_filter = nn.Conv1d(1, 12, 9, padding=4)
        self.out_filter = nn.Conv1d(12, 1, 5, padding=2)

    def forward(self, x):
        return torch.tanh(self.out_filter(torch.tanh(self.in_filter(x))))

network = Graphite()
optimizer = torch.optim.Adam(network.parameters(), lr=0.009)
validation = training_batch()
initial = mse_loss(network(validation[0]), validation[1]).item()
for _ in range(650):
    inputs, target = training_batch()
    optimizer.zero_grad()
    loss = mse_loss(network(inputs), target)
    loss.backward()
    optimizer.step()
final = mse_loss(network(validation[0]), validation[1]).item()
if final > initial / 10:
    raise RuntimeError(f"Unexpected validation loss {initial:.5f} -> {final:.5f}")
print(f"Held-out error {initial:.5f} -> {final:.5f}")

initializers = [numpy_helper.from_array(np.array([1], dtype=np.int64), "channel_axis")]
for name, parameter in network.named_parameters():
    initializers.append(numpy_helper.from_array(parameter.detach().numpy(), name))
graph = helper.make_graph([
    helper.make_node("Unsqueeze", ["audio", "channel_axis"], ["signal"]),
    helper.make_node("Conv", ["signal","in_filter.weight","in_filter.bias"], ["filtered"], pads=[4,4]),
    helper.make_node("Tanh", ["filtered"], ["colored"]),
    helper.make_node("Conv", ["colored","out_filter.weight","out_filter.bias"], ["prediction"], pads=[2,2]),
    helper.make_node("Tanh", ["prediction"], ["limited"]),
    helper.make_node("Squeeze", ["limited","channel_axis"], ["converted"]),
], "OpenVoiceFX Graphite", [helper.make_tensor_value_info("audio", TensorProto.FLOAT, [1, "frames"])],
    [helper.make_tensor_value_info("converted", TensorProto.FLOAT, [1, "frames"])], initializers)
model = helper.make_model(graph, producer_name="OpenVoiceFX", opset_imports=[helper.make_opsetid("", 17)], ir_version=9)
helper.set_model_props(model, {"license":"MIT", "voice":"Graphite", "training":"Original procedural resonators", "rate":"16000"})
onnx.checker.check_model(model)
onnx.save(model, Path(__file__).resolve().parents[1] / "models/graphite.onnx")
