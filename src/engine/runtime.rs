use pyo3::{prelude::*, types::PyDict};
use serde_json::Value;
pub(super) fn dict<'a>(py: Python<'a>, value: Value) -> PyResult<Bound<'a, PyDict>> {
    Ok(py
        .import("json")?
        .call_method1("loads", (value.to_string(),))?
        .downcast_into::<PyDict>()?)
}
pub(super) fn runtime(py: Python) -> PyResult<()> {
    let system = py.import("sys")?;
    for key in ["stdout", "stderr"] {
        if system.getattr(key)?.is_none() {
            system.setattr(
                key,
                py.import("builtins")?.call_method1("open", ("nul", "w"))?,
            )?
        }
    }
    Ok(())
}
