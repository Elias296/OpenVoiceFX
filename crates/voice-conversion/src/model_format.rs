use prost::Message;

// Partial ONNX protobuf schema. Only fields needed for the preflight policy
// are retained. The inference runtime still validates the full graph.
#[derive(Clone, PartialEq, Message)]
struct Model {
    #[prost(message, optional, tag = "7")]
    graph: Option<Graph>,
    #[prost(message, repeated, tag = "8")]
    opsets: Vec<OpSet>,
    #[prost(bytes, repeated, tag = "20")]
    training: Vec<Vec<u8>>,
    #[prost(bytes, repeated, tag = "25")]
    functions: Vec<Vec<u8>>,
    #[prost(bytes, repeated, tag = "26")]
    devices: Vec<Vec<u8>>,
}

#[derive(Clone, PartialEq, Message)]
struct OpSet {
    #[prost(string, tag = "1")]
    domain: String,
    #[prost(int64, tag = "2")]
    version: i64,
}

#[derive(Clone, PartialEq, Message)]
struct Graph {
    #[prost(message, repeated, tag = "1")]
    nodes: Vec<Node>,
    #[prost(message, repeated, tag = "5")]
    initializers: Vec<Tensor>,
    #[prost(bytes, repeated, tag = "15")]
    sparse: Vec<Vec<u8>>,
}

#[derive(Clone, PartialEq, Message)]
struct Node {
    #[prost(string, tag = "4")]
    operation: String,
    #[prost(message, repeated, tag = "5")]
    parameters: Vec<Attribute>,
    #[prost(string, tag = "7")]
    domain: String,
}

#[derive(Clone, PartialEq, Message)]
struct Attribute {
    #[prost(int64, tag = "3")]
    integer: i64,
    #[prost(message, optional, tag = "5")]
    tensor: Option<Tensor>,
    #[prost(bytes, optional, tag = "6")]
    graph: Option<Vec<u8>>,
    #[prost(int64, repeated, tag = "8")]
    integers: Vec<i64>,
    #[prost(message, repeated, tag = "10")]
    tensors: Vec<Tensor>,
    #[prost(bytes, repeated, tag = "11")]
    graphs: Vec<Vec<u8>>,
    #[prost(bytes, optional, tag = "22")]
    sparse: Option<Vec<u8>>,
    #[prost(bytes, repeated, tag = "23")]
    sparse_values: Vec<Vec<u8>>,
}

#[derive(Clone, PartialEq, Message)]
struct Tensor {
    #[prost(int64, repeated, tag = "1")]
    dims: Vec<i64>,
    #[prost(bytes, repeated, tag = "13")]
    external: Vec<Vec<u8>>,
    #[prost(int32, tag = "14")]
    location: i32,
}

impl Tensor {
    fn bounded_inline(&self) -> bool {
        self.location == 0
            && self.external.is_empty()
            && self.dims.len() <= 5
            && self.dims.iter().all(|d| (0..=8192).contains(d))
            && self
                .dims
                .iter()
                .fold(1i64, |total, d| total.saturating_mul(*d))
                <= 2_000_000
    }
}

fn standard(domain: &str) -> bool {
    domain.is_empty() || domain == "ai.onnx"
}

const SUPPORTED: &[&str] = &[
    "Add",
    "Abs",
    "AveragePool",
    "Clip",
    "Concat",
    "Constant",
    "Conv",
    "Div",
    "Elu",
    "Gelu",
    "Identity",
    "LeakyRelu",
    "Max",
    "MaxPool",
    "Min",
    "Mul",
    "Neg",
    "Pad",
    "Relu",
    "Reshape",
    "Sigmoid",
    "Squeeze",
    "Sub",
    "Tanh",
    "Transpose",
    "Unsqueeze",
];

pub fn validate(bytes: &[u8]) -> Result<(), String> {
    let model = Model::decode(bytes).map_err(|e| format!("Invalid ONNX data: {e}"))?;
    let graph = model.graph.ok_or("ONNX is missing its graph.")?;
    if model.opsets.is_empty()
        || model
            .opsets
            .iter()
            .any(|o| !standard(&o.domain) || !(11..=24).contains(&o.version))
        || !model.training.is_empty()
        || !model.functions.is_empty()
        || !model.devices.is_empty()
        || !graph.sparse.is_empty()
        || graph.nodes.is_empty()
        || graph.nodes.len() > 160
        || !graph.initializers.iter().all(Tensor::bounded_inline)
    {
        return Err(
            "Waveform v1 requires a small, self-contained inference-only ONNX graph.".into(),
        );
    }
    for node in graph.nodes {
        if !standard(&node.domain) || !SUPPORTED.contains(&node.operation.as_str()) {
            return Err(format!(
                "Operator {} is outside the Waveform v1 import contract.",
                node.operation
            ));
        }
        let inline = |a: &Attribute| {
            a.graph.is_none()
                && a.graphs.is_empty()
                && a.sparse.is_none()
                && a.sparse_values.is_empty()
                && a.tensor
                    .iter()
                    .chain(&a.tensors)
                    .all(Tensor::bounded_inline)
                && a.integers.len() <= 32
                && a.integers
                    .iter()
                    .chain(std::iter::once(&a.integer))
                    .all(|v| (-8192..=8192).contains(v))
        };
        if !node.parameters.iter().all(inline) {
            return Err("ONNX attributes exceed the inline data contract.".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks_graphite_and_rejects_graphs_outside_the_contract() {
        let graphite = include_bytes!("../../../models/graphite.onnx");
        assert!(validate(graphite).is_ok());
        let mut model = Model::decode(graphite.as_slice()).unwrap();
        model.graph.as_mut().unwrap().nodes[0].domain = "unknown.external".into();
        assert!(validate(model.encode_to_vec().as_slice()).is_err());
    }
}
