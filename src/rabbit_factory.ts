import type { AmqpConnection, RabbitMQConfig } from "@golevelup/nestjs-rabbitmq";
import { Logger } from "@nestjs/common";
import type { ConfigService } from "@nestjs/config";

//this class exists solely to encapsulate the rabbitmq setup
//its ugly static stuff just handles not having to recompute the queue name for things.
//makes more sense to have this logic in one place, as wonky as I had to do it
//root cause is that I need the rabbit connection to assert the DLQ
export class RabbitFactory {
  static logger = new Logger(RabbitFactory.name);

  //these are the vars we need to pass between the createRabbitModule and wireDLQ
  static queueDLQ = "";
  static debug: string | undefined;

  //used for amqp init
  static createRabbitModule(config: ConfigService): Promise<RabbitMQConfig> {
    const logger: Logger = RabbitFactory.logger;

    const url: string | undefined = config.get("RABBITMQ_URL");
    if (!url) {
      throw new Error("RABBITMQ_URL is not set");
    }
    let exchange: string | undefined = config.get("RABBITMQ_EXCHANGE");
    if (!exchange) {
      throw new Error("RABBITMQ_EXCHANGE is not set");
    }
    const prefetch: number = parseInt(config.get("RABBITMQ_PREFETCH") ?? "15");
    const queuePrefix = config.get("RABBITMQ_QUEUE_PREFIX");
    if (!queuePrefix) {
      throw new Error("RABBITMQ_QUEUE_PREFIX is not set");
    }
    let queueTx = `${queuePrefix}.transaction`;
    let queueIx = `${queuePrefix}.instruction`;
    let queueAcct = `${queuePrefix}.account`;
    let queueSlotStats = `${queuePrefix}.slot-stats`;

    RabbitFactory.queueDLQ = `${queuePrefix}.dead-letter`;
    RabbitFactory.debug = config.get("DEBUG_USER");
    const debugExchange = config.get("DEBUG_EXCHANGE");

    //simpler to type later
    const debug = RabbitFactory.debug;

    if (debug) {
      logger.warn(`DEBUG_USER: ${debug}`);
      queueTx += `.debug.${debug}`;
      queueIx += `.debug.${debug}`;
      queueAcct += `.debug.${debug}`;
      queueSlotStats += `.debug.${debug}`;
      RabbitFactory.queueDLQ += `.debug.${debug}`;

      if (debugExchange) {
        exchange += `.debug.${debug}`;
      }
    }

    logger.log(`RABBITMQ_EXCHANGE: ${exchange}`);
    logger.log(`RABBITMQ_PREFETCH: ${prefetch}`);
    logger.log(`RABBITMQ_QUEUE_PREFIX: ${queuePrefix}`);
    logger.log(`RABBITMQ_URL: ${url.replace(/:[^:]*@/, ":*****@")}`);
    logger.log(`queueTx: ${queueTx}`);
    logger.log(`queueIx: ${queueIx}`);
    logger.log(`queueAcct: ${queueAcct}`);
    logger.log(`queueSlotStats: ${queueSlotStats}`);
    logger.log(`queueDLQ: ${RabbitFactory.queueDLQ}`);

    //more info:
    //https://github.com/golevelup/nestjs/tree/master/packages/rabbitmq

    //fn for easily creating these below
    const createHandler = (name: string, queueName: string, routingKey: string | null = null) => ({
      [name]: {
        exchange: exchange,
        queue: queueName,
        routingKey: [`defi.${routingKey ?? name}`, `multi.${routingKey ?? name}`],
        createQueueIfNotExists: true,
        queueOptions: {
          durable: debug ? false : true,
          deadLetterExchange: RabbitFactory.queueDLQ,

          //these were used prior to server side policies

          //auto delete if debugging
          //autoDelete: debug ? true : false,
          //ttl if debugging
          //messageTtl: debug ? 1000 * 60 * 60 : undefined,
          //limit msgs if debugging
          //maxLength: debug ? 100_000 : undefined,
        },
      },
    });

    const handlers = Object.assign(
      createHandler("transaction", queueTx),
      createHandler("instruction", queueIx),
      createHandler("account", queueAcct),
      createHandler("slot_statistics", queueSlotStats, "chain.slot_statistics"),
    );
    logger.verbose(`handlers: ${JSON.stringify(handlers, null, 2)}`);

    const ret: RabbitMQConfig = {
      exchanges: [
        {
          name: exchange,
          type: "topic",
          createExchangeIfNotExists: debugExchange ? true : false,
          options: {
            //have to always use these settings because step-bigtable asserts them
            durable: true,
            autoDelete: false,
          },
        },
        {
          name: RabbitFactory.queueDLQ,
          type: "topic",
          createExchangeIfNotExists: true,
          options: {
            durable: debug ? false : true,
            autoDelete: debug ? true : false,
          },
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

  ///used by the glue class DLQInit
  ///this just asserts the dlq and binds it to the exchange
  static async postCreationAssertions(amqpConnection: AmqpConnection) {
    const debug = RabbitFactory.debug;
    const logger: Logger = RabbitFactory.logger;

    logger.log(`wireDLQ - dql: ${this.queueDLQ} debug: ${debug}`);
    await amqpConnection.channel.assertQueue(RabbitFactory.queueDLQ, {
      durable: debug ? false : true,

      //these were used prior to server side policies

      // //1hr if debugging
      // messageTtl: debug ? 1000 * 60 * 60 : undefined,
      // //1k msgs if debugging
      // maxLength: debug ? 1000 : undefined,
      // //expire if idle after 1h if debugging. autodelete wont work; we never connect
      // arguments: debug
      //   ? {
      //       "x-expires": 1000 * 60 * 60,
      //     }
      //   : undefined,
    });
    logger.log(`wireDLQ - binding`);
    await amqpConnection.channel.bindQueue(RabbitFactory.queueDLQ, RabbitFactory.queueDLQ, "#");
    logger.log(`wireDLQ - complete`);
  }
}
