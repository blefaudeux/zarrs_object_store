#![allow(missing_docs)]

use std::error::Error;

use futures::TryStreamExt;
use zarrs_object_store::AsyncObjectStore;
use zarrs_storage::{
    AsyncReadableStorageTraits, AsyncWritableStorageTraits, byte_range::ByteRange,
};

#[tokio::test]
async fn memory() -> Result<(), Box<dyn Error>> {
    let store = AsyncObjectStore::new(object_store::memory::InMemory::new());
    zarrs_storage::store_test::async_store_write(&store).await?;
    zarrs_storage::store_test::async_store_read(&store).await?;
    zarrs_storage::store_test::async_store_list(&store).await?;
    zarrs_storage::store_test::async_store_list_size(&store).await?;
    Ok(())
}

#[tokio::test]
#[cfg_attr(miri, ignore)]
async fn filesystem() -> Result<(), Box<dyn Error>> {
    let path = tempfile::TempDir::new()?;
    let store = AsyncObjectStore::new(object_store::local::LocalFileSystem::new_with_prefix(
        path.path(),
    )?);
    zarrs_storage::store_test::async_store_write(&store).await?;
    zarrs_storage::store_test::async_store_read(&store).await?;
    zarrs_storage::store_test::async_store_list(&store).await?;
    zarrs_storage::store_test::async_store_list_size(&store).await?;
    Ok(())
}

#[tokio::test]
#[cfg_attr(miri, ignore)]
async fn full_range_uses_one_get() -> Result<(), Box<dyn Error>> {
    let mut server = mockito::Server::new_async().await;
    let head = server
        .mock("HEAD", "/chunk")
        .with_status(403)
        .expect(0)
        .create_async()
        .await;
    let get = server
        .mock("GET", "/chunk")
        .match_header("range", mockito::Matcher::Missing)
        .with_body("data")
        .create_async()
        .await;
    let http = object_store::http::HttpBuilder::new()
        .with_url(server.url())
        .with_client_options(object_store::ClientOptions::new().with_allow_http(true))
        .build()?;
    let store = AsyncObjectStore::new(http);
    let bytes = store
        .get_partial(&"chunk".try_into()?, ByteRange::from(..))
        .await?;
    assert_eq!(bytes.as_deref(), Some(b"data".as_slice()));
    get.assert_async().await;
    head.assert_async().await;
    Ok(())
}

#[tokio::test]
async fn full_range_followed_by_a_suffix() -> Result<(), Box<dyn Error>> {
    let store = AsyncObjectStore::new(object_store::memory::InMemory::new());
    let key = "chunk".try_into()?;
    store.set(&key, "data".into()).await?;
    let ranges = [ByteRange::from(..), ByteRange::Suffix(2)];
    let parts: Vec<_> = store
        .get_partial_many(&key, Box::new(ranges.into_iter()))
        .await?
        .unwrap()
        .try_collect()
        .await?;
    assert_eq!(parts, ["data", "ta"]);
    Ok(())
}
