//! Fayl saqlash: lokal papka yoki S3 standartidagi bulut (Cloudflare R2). Qolgan kod farqini bilmaydi.
//!
//! Ikki alohida joy: `public` — landing/panel ko'rsatadigan suratlar, `private` — faqat API
//! ruxsat tekshirib beradigan fayllar (dars audiosi).

use std::{path::Path, sync::Arc};

use object_store::{
    Attribute, Attributes, ObjectStore, ObjectStoreExt, PutOptions, PutPayload, aws::AmazonS3Builder,
    local::LocalFileSystem, path::Path as Key,
};

use crate::config::{S3Config, StorageConfig};

#[derive(Clone, Copy)]
pub enum Space {
    Public,
    Private,
}

#[derive(Clone)]
pub struct Storage {
    public: Arc<dyn ObjectStore>,
    private: Arc<dyn ObjectStore>,
    /// Bulutmi (Content-Type faqat bulutda saqlanadi)
    pub remote: bool,
}

fn local(dir: &Path) -> anyhow::Result<Arc<dyn ObjectStore>> {
    std::fs::create_dir_all(dir)?;
    Ok(Arc::new(LocalFileSystem::new_with_prefix(dir)?))
}

fn s3(c: &S3Config, bucket: &str) -> anyhow::Result<Arc<dyn ObjectStore>> {
    Ok(Arc::new(
        AmazonS3Builder::new()
            .with_endpoint(&c.endpoint)
            .with_region(&c.region)
            .with_bucket_name(bucket)
            .with_access_key_id(&c.access_key)
            .with_secret_access_key(&c.secret_key)
            .build()?,
    ))
}

impl Storage {
    pub fn new(cfg: &StorageConfig) -> anyhow::Result<Self> {
        Ok(match &cfg.s3 {
            Some(c) => Self { public: s3(c, &c.public_bucket)?, private: s3(c, &c.private_bucket)?, remote: true },
            None => Self { public: local(&cfg.dir.join("public"))?, private: local(&cfg.dir.join("private"))?, remote: false },
        })
    }

    fn store(&self, space: Space) -> &Arc<dyn ObjectStore> {
        match space {
            Space::Public => &self.public,
            Space::Private => &self.private,
        }
    }

    pub async fn put(&self, space: Space, key: &str, bytes: Vec<u8>, content_type: &'static str) -> anyhow::Result<()> {
        let mut opts = PutOptions::default();
        if self.remote {
            opts.attributes = Attributes::from_iter([(Attribute::ContentType, content_type)]);
        }
        self.store(space).put_opts(&Key::from(key), PutPayload::from(bytes), opts).await?;
        Ok(())
    }

    /// Fayl yo'q bo'lsa `None`
    pub async fn get(&self, space: Space, key: &str) -> anyhow::Result<Option<Vec<u8>>> {
        match self.store(space).get(&Key::from(key)).await {
            Ok(r) => Ok(Some(r.bytes().await?.to_vec())),
            Err(object_store::Error::NotFound { .. }) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub async fn exists(&self, space: Space, key: &str) -> anyhow::Result<bool> {
        match self.store(space).head(&Key::from(key)).await {
            Ok(_) => Ok(true),
            Err(object_store::Error::NotFound { .. }) => Ok(false),
            Err(e) => Err(e.into()),
        }
    }

    pub async fn delete(&self, space: Space, key: &str) -> anyhow::Result<()> {
        match self.store(space).delete(&Key::from(key)).await {
            Ok(()) | Err(object_store::Error::NotFound { .. }) => Ok(()),
            Err(e) => Err(e.into()),
        }
    }

    /// `prefix` ichidagi fayllar: (kalit, oxirgi o'zgarish vaqti)
    pub async fn list(&self, space: Space, prefix: &str) -> anyhow::Result<Vec<(String, chrono::DateTime<chrono::Utc>)>> {
        let res = self.store(space).list_with_delimiter(Some(&Key::from(prefix))).await?;
        Ok(res.objects.into_iter().map(|o| (o.location.to_string(), o.last_modified)).collect())
    }
}
