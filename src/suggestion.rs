//! Finds the name that the user probably meant.

#[cfg(test)]
mod tests;

/// Returns `, did you mean 'name'?` for the closest name, or nothing if none is close.
pub fn hint<'a>(mistyped: &str, names: impl Iterator<Item = &'a String>) -> String {
    let allowed_edits = mistyped.chars().count().div_ceil(3);
    let closest = names
        .map(|name| (edit_distance(mistyped, name), name))
        .filter(|(distance, _)| *distance <= allowed_edits)
        .min();
    closest.map(|(_, name)| format!(", did you mean '{name}'?")).unwrap_or_default()
}

/// Number of characters to insert, delete or replace to turn one text into the other (Levenshtein).
fn edit_distance(from: &str, to: &str) -> usize {
    let to: Vec<char> = to.chars().collect();
    // Distances from the characters read so far to every prefix of `to`.
    let mut distances: Vec<usize> = (0..=to.len()).collect();
    for (row, from_char) in from.chars().enumerate() {
        let mut diagonal = row;
        let mut left = row + 1;
        distances[0] = left;
        for (to_char, distance) in to.iter().zip(&mut distances[1..]) {
            let above = *distance;
            let replaced = diagonal + usize::from(from_char != *to_char);
            left = replaced.min(above + 1).min(left + 1);
            *distance = left;
            diagonal = above;
        }
    }
    distances[to.len()]
}
