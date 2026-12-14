//! In-memory exact cosine-similarity index.
//!
//! Vectors are normalized once on insert and stored in one contiguous buffer,
//! so a search is a single dot product per entry.

use rayon::prelude::*;
use std::collections::HashMap;

pub struct Index {
    dimension: usize,
    ids: Vec<String>,
    positions: HashMap<String, usize>,
    data: Vec<f32>,
}

impl Index {
    pub fn new(dimension: usize) -> Result<Self, String> {
        if dimension == 0 {
            return Err("dimension must be greater than zero".into());
        }
        Ok(Self {
            dimension,
            ids: Vec::new(),
            positions: HashMap::new(),
            data: Vec::new(),
        })
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn contains(&self, id: &str) -> bool {
        self.positions.contains_key(id)
    }

    /// Insert a vector, replacing any existing vector with the same id.
    pub fn upsert(&mut self, id: String, mut vector: Vec<f32>) -> Result<(), String> {
        self.prepare(&mut vector)?;
        match self.positions.get(&id) {
            Some(&position) => {
                let start = position * self.dimension;
                self.data[start..start + self.dimension].copy_from_slice(&vector);
            }
            None => {
                self.positions.insert(id.clone(), self.ids.len());
                self.ids.push(id);
                self.data.extend_from_slice(&vector);
            }
        }
        Ok(())
    }

    /// Remove a vector by moving the last entry into its slot.
    pub fn remove(&mut self, id: &str) -> bool {
        let Some(position) = self.positions.remove(id) else {
            return false;
        };
        let last = self.ids.len() - 1;
        if position != last {
            let start = last * self.dimension;
            self.data
                .copy_within(start..start + self.dimension, position * self.dimension);
            self.positions.insert(self.ids[last].clone(), position);
        }
        self.ids.swap_remove(position);
        self.data.truncate(last * self.dimension);
        true
    }

    pub fn clear(&mut self) {
        self.ids.clear();
        self.positions.clear();
        self.data.clear();
    }

    /// Return up to `top_k` (id, similarity) pairs, most similar first.
    pub fn search(&self, mut query: Vec<f32>, top_k: usize) -> Result<Vec<(String, f32)>, String> {
        self.prepare(&mut query)?;
        let mut scored: Vec<(usize, f32)> = self
            .data
            .par_chunks_exact(self.dimension)
            .map(|vector| vector.iter().zip(&query).map(|(a, b)| a * b).sum())
            .enumerate()
            .collect();

        scored.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        scored.truncate(top_k);
        Ok(scored
            .into_iter()
            .map(|(position, score)| (self.ids[position].clone(), score))
            .collect())
    }

    /// Validate a vector and scale it to unit length (zero vectors stay zero).
    fn prepare(&self, vector: &mut [f32]) -> Result<(), String> {
        if vector.len() != self.dimension {
            return Err(format!(
                "expected a vector of dimension {}, got {}",
                self.dimension,
                vector.len()
            ));
        }
        if vector.iter().any(|x| !x.is_finite()) {
            return Err("vector contains NaN or infinite values".into());
        }
        let norm = vector.iter().map(|x| x * x).sum::<f32>().sqrt();
        if norm > 0.0 {
            vector.iter_mut().for_each(|x| *x /= norm);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index() -> Index {
        let mut index = Index::new(2).unwrap();
        index.upsert("east".into(), vec![1.0, 0.0]).unwrap();
        index.upsert("north".into(), vec![0.0, 5.0]).unwrap();
        index.upsert("west".into(), vec![-2.0, 0.0]).unwrap();
        index
    }

    fn ids(index: &Index, query: [f32; 2]) -> Vec<String> {
        let results = index.search(query.to_vec(), 10).unwrap();
        results.into_iter().map(|(id, _)| id).collect()
    }

    #[test]
    fn ranks_by_cosine_similarity() {
        assert_eq!(ids(&index(), [3.0, 1.0]), ["east", "north", "west"]);
    }

    #[test]
    fn upsert_replaces_existing_vector() {
        let mut index = index();
        index.upsert("east".into(), vec![-1.0, -1.0]).unwrap();
        assert_eq!(index.len(), 3);
        assert_eq!(ids(&index, [-1.0, -1.0])[0], "east");
    }

    #[test]
    fn remove_keeps_remaining_vectors_aligned() {
        let mut index = index();
        assert!(index.remove("east"));
        assert!(!index.remove("east"));
        assert_eq!(ids(&index, [-1.0, 0.0]), ["west", "north"]);
        assert!(index.remove("north"));
        assert!(index.remove("west"));
        assert!(ids(&index, [1.0, 0.0]).is_empty());
    }

    #[test]
    fn rejects_invalid_vectors() {
        let mut index = index();
        assert!(index.upsert("short".into(), vec![1.0]).is_err());
        assert!(index.upsert("nan".into(), vec![f32::NAN, 0.0]).is_err());
        assert!(index.search(vec![1.0], 1).is_err());
        assert!(Index::new(0).is_err());
    }
}
