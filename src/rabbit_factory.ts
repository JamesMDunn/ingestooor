import { Logger } from "@nestjs/common";
import type { ConfigService } from "@nestjs/config";

export function createRabbitModule(config: ConfigService) {
  const logger: Logger = new Logger("createRabbitModule");

  const url: string | undefined = config.get("RABBITMQ_URL");
  const exchange: string | undefined = config.get("RABBITMQ_EXCHANGE");
  if (!url) {
    throw new Error("RABBITMQ_URL is not set");
  }
  if (!exchange) {
    throw new Error("RABBITMQ_EXCHANGE is not set");
  }
  const prefetch: number = parseInt(config.get("RABBITMQ_PREFETCH") ?? "15");
  let queueTx = `${config.get("RABBITMQ_QUEUE_PREFIX")}.transaction`;
  let queueIx = `${config.get("RABBITMQ_QUEUE_PREFIX")}.instruction`;
  let queueAcct = `${config.get("RABBITMQ_QUEUE_PREFIX")}.account`;
  const debug = config.get("DEBUG_USER");

  if (debug) {
    logger.warn(`DEBUG_USER: ${debug}`);
    queueTx += `.${debug}`;
    queueIx += `.${debug}`;
    queueAcct += `.${debug}`;
  }

  logger.log(`RABBITMQ_EXCHANGE: ${exchange}`);
  logger.log(`RABBITMQ_PREFETCH: ${prefetch}`);
  logger.log(`RABBITMQ_QUEUE_PREFIX: ${config.get("RABBITMQ_QUEUE_PREFIX")}`);
  logger.log(`RABBITMQ_URL: ${url.replace(/:[^:]*@/, ":*****@")}`);
  logger.log(`queueTx: ${queueTx}`);
  logger.log(`queueIx: ${queueIx}`);
  logger.log(`queueAcct: ${queueAcct}`);

  //more info:
  //https://github.com/golevelup/nestjs/tree/master/packages/rabbitmq

  const createHandler = (name: string, queueName: string) => ({
    [name]: {
      exchange: exchange,
      queue: queueName,
      routingKey: `defi.${name}`,
      createQueueIfNotExists: true,
      queueOptions: {
        durable: debug ? false : true,
        autoDelete: debug ? true : false,
        messageTtl: debug ? 1000 * 60 * 60 : undefined,
        maxLength: debug ? 1000 : undefined,
      },
    },
  });
  const handlers = Object.assign(
    createHandler("transaction", queueTx),
    createHandler("instruction", queueIx),
    createHandler("account", queueAcct),
  );
  logger.verbose(`handlers: ${JSON.stringify(handlers, null, 2)}`);

  const ret = {
    exchanges: [
      {
        name: exchange,
        type: "topic",
        createExchangeIfNotExists: false,
      },
    ],
    channels: {
      "primary-channel": {
        prefetchCount: prefetch,
        default: true,
      },
    },
    handlers: handlers,
    uri: [url],
    connectionInitOptions: { wait: true },
  };
  return Promise.resolve(ret);
}
