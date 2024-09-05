use anyhow::{Context, Result};
use lapin::{
    options::{ExchangeDeclareOptions, QueueBindOptions, QueueDeclareOptions},
    types::{AMQPValue, FieldTable},
    Connection, ExchangeKind,
};

#[derive(Clone, Debug)]
pub struct UserRabbitQueueInfo {
    pub exchange_name: String,
    pub msg_exchange_options: ExchangeDeclareOptions,
    pub schema_exchange_options: ExchangeDeclareOptions,
    pub msg_dlx_options: ExchangeDeclareOptions,
    pub schema_dlx_options: ExchangeDeclareOptions,
    pub incoming_queue_name: String,
    pub schema_queue_name: String,
    pub dlq_name: String,
    pub schema_dlq_name: String,
    pub queue_options: QueueDeclareOptions,
}

pub async fn connect_to_rabbit(connection_string: &str) -> Result<Connection> {
    let regex = regex::Regex::new(r"(amqps?:.+:)(.+)(@.*)").unwrap();
    let redacted_con_string = regex.replace_all(connection_string, "${1}redacted${3}");
    log::debug!("connection string: {redacted_con_string}");

    amqp_connect(connection_string, "ingestooor-rabbit-factory").await
}

pub async fn amqp_connect(addr: impl AsRef<str>, name: &'static str) -> Result<lapin::Connection> {
    lapin::Connection::connect(
        addr.as_ref(),
        lapin::ConnectionProperties::default()
            .with_connection_name(
                format!(
                    "{}@{}",
                    name,
                    hostname::get()
                        .context("Failed to get system hostname")?
                        .into_string()
                        .map_err(|_| anyhow::anyhow!("Failed to parse system hostname"))?,
                )
                .into(),
            )
            .with_executor(tokio_executor_trait::Tokio::current())
            .with_reactor(tokio_reactor_trait::Tokio),
    )
    .await
    .context("Failed to connect to the AMQP server")
}

pub fn get_queue_info(
    prefix: String,
    exchange_name: String,
    debug_user: Option<String>,
    debug_exchange: bool,
    auto_delete_queues_setting: Option<bool>,
) -> UserRabbitQueueInfo {
    let mut schema_queue_name = format!("{prefix}.schema");
    let mut incoming_queue_name = format!("{prefix}.incoming");
    let mut dlq_name = format!("{incoming_queue_name}.dead-letter");
    let mut schema_dlq_name = format!("{schema_queue_name}.dead-letter");
    let mut exchange_name = exchange_name;

    let is_debug = debug_user.is_some();

    if let Some(ref username) = debug_user {
        // Add debug username to queue names
        incoming_queue_name.push_str(&format!(".debug.{username}"));
        dlq_name.push_str(&format!(".debug.{username}"));
        schema_queue_name.push_str(&format!(".debug.{username}"));
        schema_dlq_name.push_str(&format!(".debug.{username}"));

        if debug_exchange {
            exchange_name.push_str(&format!(".debug.{username}"));
        }
    }

    // Auto-delete by default, but only if debug is enabled
    let defaulted_auto_delete_setting = auto_delete_queues_setting.unwrap_or(true);
    let auto_delete = defaulted_auto_delete_setting && is_debug;

    let queue_options = QueueDeclareOptions {
        durable: !is_debug,
        auto_delete,
        exclusive: auto_delete,
        ..Default::default()
    };

    let schema_exchange_options = ExchangeDeclareOptions {
        durable: true,
        auto_delete: false,
        ..Default::default()
    };

    let msg_exchange_options = ExchangeDeclareOptions {
        durable: !debug_exchange,
        // Only delete this exchange if explicitly a debug exchange, and if the setting allows it
        auto_delete: debug_exchange && defaulted_auto_delete_setting,
        ..Default::default()
    };

    let msg_dlx_options = ExchangeDeclareOptions {
        durable: !debug_exchange,
        auto_delete,
        ..Default::default()
    };

    let schema_dlx_options = ExchangeDeclareOptions {
        durable: !is_debug,
        auto_delete,
        ..Default::default()
    };

    UserRabbitQueueInfo {
        exchange_name,
        msg_exchange_options,
        schema_exchange_options,
        msg_dlx_options,
        schema_dlx_options,
        incoming_queue_name,
        schema_queue_name,
        dlq_name,
        schema_dlq_name,
        queue_options,
    }
}

pub async fn assert_rabbit_schema<'a>(
    rabbit: &'a Connection,
    queue_info: &UserRabbitQueueInfo,
) -> Result<()> {
    let UserRabbitQueueInfo {
        exchange_name,
        msg_exchange_options,
        schema_exchange_options,
        msg_dlx_options,
        schema_dlx_options,
        incoming_queue_name,
        schema_queue_name,
        dlq_name,
        schema_dlq_name,
        queue_options,
    } = queue_info.clone();

    let schema_publish_channel = rabbit.create_channel().await.unwrap();
    let mut incoming_queue_args = FieldTable::default();

    incoming_queue_args.insert(
        "x-dead-letter-exchange".into(),
        AMQPValue::LongString(dlq_name.clone().into()),
    );

    log::info!("Declaring Incoming TX exchange: {exchange_name}");
    schema_publish_channel
        .exchange_declare(
            &exchange_name,
            ExchangeKind::Topic,
            msg_exchange_options,
            FieldTable::default(),
        )
        .await?;

    // Declare Incoming TX DL Exchange (DLX)
    log::info!("Declaring Incoming TX DLX: {dlq_name}");
    schema_publish_channel
        .exchange_declare(
            &dlq_name,
            ExchangeKind::Topic,
            msg_dlx_options,
            FieldTable::default(),
        )
        .await?;

    // Declare Incoming TX DLQ
    log::info!("Declaring Incoming TX DLQ: {dlq_name}");
    schema_publish_channel
        .queue_declare(&dlq_name, queue_options, FieldTable::default())
        .await?;

    // Bind Incoming TX DLX -> Incoming TX DLQ
    schema_publish_channel
        .queue_bind(
            &dlq_name,
            &dlq_name,
            "#",
            QueueBindOptions::default(),
            FieldTable::default(),
        )
        .await?;

    // Declare Incoming TX Queue
    log::info!("Declaring Incoming TX Queue: {incoming_queue_name}");
    schema_publish_channel
        .queue_declare(&incoming_queue_name, queue_options, incoming_queue_args)
        .await?;

    // Bind `mainnet.confirmed.messages` -> Incoming Queue
    log::info!(
        "Binding Incoming TX Queue: {incoming_queue_name} to defi.# on exchange {exchange_name}"
    );
    schema_publish_channel
        .queue_bind(
            &incoming_queue_name,
            exchange_name.as_ref(),
            "defi.#",
            QueueBindOptions::default(),
            FieldTable::default(),
        )
        .await?;
    log::info!(
        "Binding Incoming TX Queue: {incoming_queue_name} to multi.# on exchange {exchange_name}"
    );
    schema_publish_channel
        .queue_bind(
            &incoming_queue_name,
            exchange_name.as_ref(),
            "multi.#",
            QueueBindOptions::default(),
            FieldTable::default(),
        )
        .await?;

    //outgoing topology
    log::info!("Declaring schema exchange: {schema_queue_name}");
    schema_publish_channel
        .exchange_declare(
            &schema_queue_name,
            ExchangeKind::Topic,
            schema_exchange_options,
            FieldTable::default(),
        )
        .await?;

    let mut incoming_schema_queue_args = FieldTable::default();
    incoming_schema_queue_args.insert(
        "x-dead-letter-exchange".into(),
        AMQPValue::LongString(schema_dlq_name.clone().into()),
    );

    log::info!("Declaring schema queue: {schema_queue_name}");
    schema_publish_channel
        .queue_declare(
            &schema_queue_name,
            queue_options,
            incoming_schema_queue_args,
        )
        .await?;

    log::info!(
        "Binding schema queue: {schema_queue_name} to schema.* on exchange {schema_queue_name}"
    );
    schema_publish_channel
        .queue_bind(
            &schema_queue_name,
            schema_queue_name.as_ref(),
            "#",
            QueueBindOptions::default(),
            FieldTable::default(),
        )
        .await?;

    // Declare Schema DL Exchange (DLX)
    log::info!("Declaring Schema DLX: {schema_dlq_name}");
    schema_publish_channel
        .exchange_declare(
            &schema_dlq_name,
            ExchangeKind::Topic,
            schema_dlx_options,
            FieldTable::default(),
        )
        .await?;

    // Declare DLQ
    log::info!("Declaring DLQ: {schema_dlq_name}");
    schema_publish_channel
        .queue_declare(&schema_dlq_name, queue_options, FieldTable::default())
        .await?;

    // Bind DLX -> DLQ (Queue)
    schema_publish_channel
        .queue_bind(
            &schema_dlq_name,
            &schema_dlq_name,
            "#",
            QueueBindOptions::default(),
            FieldTable::default(),
        )
        .await?;

    schema_publish_channel.close(200, "Bye").await?;

    Ok(())
}
