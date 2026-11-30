//! The type `tensor` (`spec/meta/types.yaml`): a dense array of one dtype and one fixed shape,
//! modelspec's tensor, and its values.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::node::Node;

/// The most dimensions of a tensor type.
pub const TENSOR_RANK_LIMIT: usize = 4;
/// The largest dimension of a tensor type.
pub const TENSOR_DIM_LIMIT: u32 = 4096;

/// The element type of a tensor: modelspec's `f32` and `i32`; no other dtype is in v0.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dtype {
    /// IEEE 754 binary32.
    F32,
    /// Two's complement 32-bit integers.
    I32,
}

impl Dtype {
    /// The dtype as a document and modelspec spell it.
    pub fn as_str(self) -> &'static str {
        match self {
            Dtype::F32 => "f32",
            Dtype::I32 => "i32",
        }
    }
}

impl fmt::Display for Dtype {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// The dtype and shape of a tensor type: one to four dimensions, each from 1 to 4096.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TensorType {
    /// The element type.
    pub dtype: Dtype,
    /// The dimensions, outermost first.
    pub dims: Vec<u32>,
}

impl TensorType {
    /// The number of elements of a value of this type.
    pub fn elements(&self) -> usize {
        self.dims
            .iter()
            .map(|dim| usize::try_from(*dim).unwrap_or(usize::MAX))
            .fold(1, usize::saturating_mul)
    }

    /// The type as modelspec writes it: `Tensor<f32, [1, 3]>`.
    pub fn modelspec(&self) -> String {
        let dims: Vec<String> = self.dims.iter().map(ToString::to_string).collect();
        format!("Tensor<{}, [{}]>", self.dtype, dims.join(", "))
    }

    /// Reads `[<dtype>, [<dim>, ...]]`, the value of the key `tensor` of a type.
    pub(crate) fn from_node(node: &Node) -> Result<Self, String> {
        let form = "a tensor is {tensor: [<dtype>, [<dim>, ...]]}, the dtype f32 or i32";
        let Some([dtype, dims]) = node.as_seq() else {
            return Err(form.to_owned());
        };
        let dtype = match dtype.as_str() {
            Some("f32") => Dtype::F32,
            Some("i32") => Dtype::I32,
            _ => return Err(format!("{form}, not {}", dtype.shape())),
        };
        let dims = dims.as_seq().ok_or_else(|| form.to_owned())?;
        if dims.is_empty() || dims.len() > TENSOR_RANK_LIMIT {
            return Err(format!(
                "a tensor has one to {TENSOR_RANK_LIMIT} dimensions, not {}",
                dims.len()
            ));
        }
        let dims = dims
            .iter()
            .map(|dim| match dim {
                Node::Int(value) => u32::try_from(*value)
                    .ok()
                    .filter(|value| (1..=TENSOR_DIM_LIMIT).contains(value))
                    .ok_or_else(|| {
                        format!("a dimension is from 1 to {TENSOR_DIM_LIMIT}, not {value}")
                    }),
                other => Err(format!("a dimension is an integer, not {}", other.shape())),
            })
            .collect::<Result<Vec<u32>, String>>()?;
        Ok(Self { dtype, dims })
    }
}

impl fmt::Display for TensorType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let dims: Vec<String> = self.dims.iter().map(ToString::to_string).collect();
        write!(
            formatter,
            "{{tensor: [{}, [{}]]}}",
            self.dtype,
            dims.join(", ")
        )
    }
}

/// A value of a tensor type: its dims and its elements in row-major order. An `f32` element is
/// never NaN and a negative zero is held as `0`, so two tensors are equal exactly when they
/// have one shape and every pair of elements is equal as numbers (rule `evaluation`), and
/// equality, order and hash agree. Held in a box, so that a value of any type stays small.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Tensor {
    inner: Box<Inner>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Inner {
    dims: Vec<u32>,
    elements: Elements,
}

/// The elements of a tensor: `f32` by their bits, never NaN and never a negative zero.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Elements {
    F32(Vec<u32>),
    I32(Vec<i32>),
}

impl Tensor {
    /// An `f32` tensor of `dims` holding `elements` in row-major order; `None` when an element
    /// is NaN or the count is not the shape's.
    pub fn f32(dims: Vec<u32>, elements: &[f32]) -> Option<Self> {
        if elements.iter().any(|element| element.is_nan()) {
            return None;
        }
        let bits = elements
            .iter()
            .map(|element| {
                if *element == 0.0 {
                    0
                } else {
                    element.to_bits()
                }
            })
            .collect();
        Self::checked(dims, Elements::F32(bits))
    }

    /// An `i32` tensor of `dims` holding `elements` in row-major order; `None` when the count
    /// is not the shape's.
    pub fn i32(dims: Vec<u32>, elements: Vec<i32>) -> Option<Self> {
        Self::checked(dims, Elements::I32(elements))
    }

    fn checked(dims: Vec<u32>, elements: Elements) -> Option<Self> {
        let tensor = Self {
            inner: Box::new(Inner { dims, elements }),
        };
        (tensor.len() == tensor.ty().elements()).then_some(tensor)
    }

    /// The dtype.
    pub fn dtype(&self) -> Dtype {
        match self.inner.elements {
            Elements::F32(_) => Dtype::F32,
            Elements::I32(_) => Dtype::I32,
        }
    }

    /// The dimensions, outermost first.
    pub fn dims(&self) -> &[u32] {
        &self.inner.dims
    }

    /// The tensor type this value has.
    pub fn ty(&self) -> TensorType {
        TensorType {
            dtype: self.dtype(),
            dims: self.inner.dims.clone(),
        }
    }

    /// The number of elements.
    pub fn len(&self) -> usize {
        match &self.inner.elements {
            Elements::F32(bits) => bits.len(),
            Elements::I32(values) => values.len(),
        }
    }

    /// Whether the tensor holds no element; never, for a tensor of a type.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The `f32` elements in row-major order; empty for an `i32` tensor.
    pub fn f32_elements(&self) -> Vec<f32> {
        match &self.inner.elements {
            Elements::F32(bits) => bits.iter().map(|bits| f32::from_bits(*bits)).collect(),
            Elements::I32(_) => Vec::new(),
        }
    }

    /// The `i32` elements in row-major order; empty for an `f32` tensor.
    pub fn i32_elements(&self) -> &[i32] {
        match &self.inner.elements {
            Elements::F32(_) => &[],
            Elements::I32(values) => values,
        }
    }

    /// The elements in little-endian bytes, row-major, with no header and no padding: the
    /// dense form of a sample (rule `recording`).
    pub fn le_bytes(&self) -> Vec<u8> {
        match &self.inner.elements {
            Elements::F32(bits) => bits.iter().flat_map(|bits| bits.to_le_bytes()).collect(),
            Elements::I32(values) => values
                .iter()
                .flat_map(|value| value.to_le_bytes())
                .collect(),
        }
    }
}
