#[cfg(any(target_os = "macos", test))]
pub(super) fn moved_origin(origin: [f64; 2], start: [f64; 2], current: [f64; 2]) -> [f64; 2] {
    [
        origin[0] + current[0] - start[0],
        origin[1] + current[1] - start[1],
    ]
}

#[cfg(test)]
mod tests;
