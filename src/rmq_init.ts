import { AmqpConnection } from "@golevelup/nestjs-rabbitmq";
import { Injectable } from "@nestjs/common";

import { RabbitFactory } from "./rabbit_factory";

/// this class is just glue to make sure the DLQ is wired up
@Injectable()
export class RabbitMQInit {
  constructor(private amqpConnection: AmqpConnection) {}
  async init() {
    await RabbitFactory.postCreationAssertions(this.amqpConnection);
  }
}
