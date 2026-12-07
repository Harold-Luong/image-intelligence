use anyhow::{Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{BufReader, Read},
    path::Path,
    time::Duration,
};

const DIMENSIONS: usize = 384;

// Increase this version when preprocessing or
// embedding extraction logic changes.
const FEATURE_VERSION: &str = "dinov2-small-cls-preprocess-v1";

pub struct EmbeddingCache {
    connection: Connection,
    model_key: String,
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let file = File::open(path)?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();

    let mut buffer = [0_u8; 65536];

    loop {
        let count = reader.read(&mut buffer)?;

        if count == 0 {
            break;
        }

        hasher.update(&buffer[..count]);
    }

    Ok(format!("{:x}", hasher.finalize()))
}

impl EmbeddingCache {
    pub fn model_key(&self) -> &str {
        &self.model_key
    }
    pub fn new(database_path: &Path, model_path: &Path) -> Result<Self> {
        let connection = Connection::open(database_path)?;

        connection.busy_timeout(Duration::from_secs(5))?;

        connection.execute_batch(
            "
            PRAGMA journal_mode = WAL;

            CREATE TABLE IF NOT EXISTS embeddings (
                image_hash TEXT NOT NULL,
                model_key TEXT NOT NULL,
                dimensions INTEGER NOT NULL,
                vector BLOB NOT NULL,

                PRIMARY KEY (
                    image_hash,
                    model_key
                )
            );
            ",
        )?;

        let model_hash = sha256_file(model_path)?;

        let model_key = format!("{}:{}", FEATURE_VERSION, model_hash);

        Ok(Self {
            connection,
            model_key,
        })
    }

    pub fn get(&self, image_hash: &str) -> Result<Option<Vec<f32>>> {
        self.get_key(image_hash, &self.model_key)
    }

    // Additive key namespace: no schema migration or invalidation of legacy rows.
    pub fn get_view(
        &self,
        image_hash: &str,
        view: crate::multiscale::ImageView,
    ) -> Result<Option<Vec<f32>>> {
        self.get_key(image_hash, &view.cache_key(&self.model_key))
    }

    fn get_key(&self, image_hash: &str, model_key: &str) -> Result<Option<Vec<f32>>> {
        let bytes: Option<Vec<u8>> = self
            .connection
            .query_row(
                "
                SELECT vector
                FROM embeddings
                WHERE image_hash = ?1
                  AND model_key = ?2
                  AND dimensions = ?3
                ",
                params![image_hash, model_key, DIMENSIONS as i64],
                |row| row.get(0),
            )
            .optional()?;

        let Some(bytes) = bytes else {
            return Ok(None);
        };

        if bytes.len() != DIMENSIONS * 4 {
            return Ok(None);
        }

        let embedding: Vec<f32> = bytes
            .chunks_exact(4)
            .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
            .collect();

        if !valid_embedding(&embedding) {
            return Ok(None);
        }

        Ok(Some(embedding))
    }

    pub fn put(&self, image_hash: &str, embedding: &[f32]) -> Result<()> {
        self.put_key(image_hash, &self.model_key, embedding)
    }

    pub fn put_view(
        &self,
        image_hash: &str,
        view: crate::multiscale::ImageView,
        embedding: &[f32],
    ) -> Result<()> {
        self.put_key(image_hash, &view.cache_key(&self.model_key), embedding)
    }

    fn put_key(&self, image_hash: &str, model_key: &str, embedding: &[f32]) -> Result<()> {
        ensure!(valid_embedding(embedding), "Invalid embedding");

        let bytes: Vec<u8> = embedding
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();

        self.connection.execute(
            "
            INSERT OR REPLACE INTO embeddings (
                image_hash,
                model_key,
                dimensions,
                vector
            )
            VALUES (?1, ?2, ?3, ?4)
            ",
            params![image_hash, model_key, DIMENSIONS as i64, bytes],
        )?;

        Ok(())
    }
}

pub(crate) fn valid_embedding(values: &[f32]) -> bool {
    if values.len() != DIMENSIONS || !values.iter().all(|v| v.is_finite()) {
        return false;
    }

    let norm = values.iter().map(|v| v * v).sum::<f32>().sqrt();

    (norm - 1.0).abs() < 0.001
}
