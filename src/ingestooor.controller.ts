import { Payload, Ctx, RmqContext, EventPattern } from '@nestjs/microservices';

export class IngestooorController {

  @EventPattern(undefined) //nestjs doesn't actually use rabbitmq routingkey
  receiveMessage(@Payload() data: any, @Ctx() context: RmqContext) {
    const channel = context.getChannelRef();
    const msg = context.getMessage();
    const acker = () => channel.ack(msg);

    console.log(data);
    acker();
  }
}