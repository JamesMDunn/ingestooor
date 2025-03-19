use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    thread,
};

use account_provider::ArchiveSnapshotAccountProvider;
use anyhow::Context;
use ch_writer_lite::CHWriterLite;
use clap::{Parser, Subcommand};
use itertools::Itertools;
use regex::Regex;
use solana_client::rpc_config::RpcBlockConfig;
use std::sync::mpsc;
use step_ingestooor_engine::ts_cache_manager::TsCacheManager;
use step_ingestooor_parsers::state_source::{StateSource, StateSourceParserManager};
use step_ingestooor_sdk::trait_defs::cache::TimeSeriesCacheLike;

mod account_provider;
mod ch_writer_lite;

pub(crate) const SCHEMA_CHANNEL_BUFFER_SIZE: usize = 20_000;
pub(crate) const ACCT_READ_BUFFER_SIZE: usize = 25_000;
pub(crate) const DATA_WRITE_CHUNK_SIZE: usize = 1_000;

#[derive(Parser)]
pub struct Args {
    /// The name of the parser to run
    #[clap(short, long)]
    parser: String,

    /// The data to pass to the parser, if any.
    /// Interpreted as a `String`, but can be deserialized by the parser (manually) as needed
    #[clap(short, long)]
    data: Option<String>,

    /// The postgress hostname
    #[clap(long, env)]
    pub pg_host: Option<String>,

    /// The postgres port
    #[clap(long, env)]
    pub pg_port: Option<u16>,

    /// The postgres username
    #[clap(long, env)]
    pub pg_user: Option<String>,

    /// The postgres password
    #[clap(long, env)]
    pub pg_password: Option<String>,

    /// The postgres database
    #[clap(long, env)]
    pub pg_database: Option<String>,

    #[clap(long, env)]
    pub pg_url: Option<String>,

    #[clap(subcommand)]
    pub target: StateTarget,

    #[clap(long, env, parse(try_from_str), default_value = "false")]
    pub dry_run: bool,

    #[clap(long, env)]
    pub ch_url: Option<String>,
}

#[derive(Subcommand)]
pub enum StateTarget {
    DB(DBTarget),
}

#[derive(Parser)]
pub struct DBTarget {
    #[clap(long, env)]
    pub snapshot_path: String,

    #[clap(long, env)]
    pub rpc_url: String,

    #[clap(long, env, default_value = "5")]
    pub pg_deadlock_retries: u8,

    #[clap(long, env, parse(try_from_str), default_value = "false")]
    pub dry_run: bool,

    #[clap(long, env, default_value = "1")]
    pub read_threads: usize,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenv::dotenv().ok();
    env_logger::init();
    let args = Args::parse();

    // Clickhouse
    let ch_client = clickhouse::Client::default()
        .with_url(args.ch_url.unwrap());

    // setup postgres for caching
    let ts_cache = if args.pg_host.is_some() {
        let mut config = deadpool_postgres::Config::new();
        config.host.clone_from(&args.pg_host);
        config.port = args.pg_port;
        config.user.clone_from(&args.pg_user);
        config.password.clone_from(&args.pg_password);
        config.dbname.clone_from(&args.pg_database);
        config.pool = Some(deadpool_postgres::PoolConfig {
            max_size: 1,
            ..Default::default()
        });

        Some(config)
    } else {
        None
    };

    let parser_name = args.parser;
    let precursor_data = args.data;

    match args.target {
        StateTarget::DB(db) => {
            init_database(
                ch_client,
                db,
                parser_name,
                precursor_data,
                ts_cache,
            )
            .await?
        }
    };

    Ok(())
}

async fn init_database(
    ch_client: clickhouse::Client,
    db: DBTarget,
    parser_name: String,
    precursor_data: Option<String>,
    pg_config: Option<deadpool_postgres::Config>,
) -> anyhow::Result<()> {
    log::info!("PG deadlock retries: {}", db.pg_deadlock_retries);
    let ts_cache = TsCacheManager::new(pg_config).await;

    // Find the parser matching this name
    log::info!("setting up parser manager");
    let parser = StateSourceParserManager::get_parser_by_name(&parser_name)
        .context(format!("No parser found with this name! {}", &parser_name))?;

    let (tx, rx) = mpsc::sync_channel(SCHEMA_CHANNEL_BUFFER_SIZE);

    thread::spawn(
        #[allow(clippy::unwrap_used)]
        move || {
            //Setup bank
            let snapshot_path = db.snapshot_path.clone();
            let slot_regex = Regex::new(r"snapshot-(\d+)-").unwrap();
            let slot = slot_regex
                .captures(&snapshot_path)
                .expect("No slot found in snapshot path")
                .get(1)
                .expect("No slot found in snapshot path")
                .as_str()
                .parse::<u64>()
                .expect("Failed to parse slot from snapshot path");

            log::info!("getting block time for slot {}", slot);
            let solana_client = solana_client::rpc_client::RpcClient::new(db.rpc_url);
            let block = solana_client
                .get_block_with_config(
                    slot,
                    RpcBlockConfig {
                        max_supported_transaction_version: Some(2),
                        ..Default::default()
                    },
                )
                .unwrap();
            let block_time = block.block_time.unwrap();
            log::info!("blocktime is: {}", block_time);
            log::info!("setting up snapshot extrator from {}", &snapshot_path);
            let acct_provider = ArchiveSnapshotAccountProvider {
                snapshot_path,
                block_time,
                threads: db.read_threads,
            };

            log::info!("getting state data stream from parser");
            parser
                .get_state(precursor_data, acct_provider, tx, &ts_cache)
                .unwrap();
        },
    );

    let (data_tx, data_rx) = crossbeam::channel::bounded(100);

    log::info!("starting chunker loop");
    tokio::spawn(
        #[allow(clippy::unwrap_used)]
        async move {
            for dooots in &rx.into_iter().chunks(DATA_WRITE_CHUNK_SIZE) {
                let dooots = dooots.collect::<Vec<_>>();
                data_tx.send(dooots).unwrap();
            }
        },
    );

    log::info!(
        "{} starting data writer tasks",
        if db.dry_run { "[DRY RUN]" } else { "" }
    );
    let cnt = Arc::new(AtomicU64::new(0));
    let tasks = (0..3).map(|_| {
        let data_rx = data_rx.clone();
        let cnt = cnt.clone();
        let mut data_writer = CHWriterLite::new(ch_client.clone());
        tokio::spawn(
            #[allow(clippy::unwrap_used)]
            async move {
                while let Ok(dooots) = data_rx.recv() {
                    if !db.dry_run {
                        data_writer.write_doots(&dooots).await.unwrap();
                        data_writer.flush().await.unwrap();
                    }
                    cnt.fetch_add(dooots.len() as u64, Ordering::Relaxed);
                    let cnt = cnt.load(Ordering::Relaxed);
                    if cnt % (5 * DATA_WRITE_CHUNK_SIZE as u64) == 0 {
                        log::info!(
                            "{} wrote {} dooots",
                            if db.dry_run { "[DRY RUN]" } else { "" },
                            cnt
                        );
                    }
                }
                data_writer.end().await.unwrap();
            },
        )
    });

    log::info!("waiting for data writer tasks to complete");
    futures::future::join_all(tasks).await;

    log::info!("writing state completed");

    Ok(())
}
