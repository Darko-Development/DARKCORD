use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum ExprOp {
    Replace(Vec<Value>),
    Upsert(Value),
    Remove(u64),
}
