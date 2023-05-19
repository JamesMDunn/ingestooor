import { Injectable, Logger } from "@nestjs/common";
import { RabbitSubscribe } from "@golevelup/nestjs-rabbitmq";
import { Transaction } from "@solana/web3.js";

@Injectable()
export class IngestooorService {
    constructor() {}
    private logger: Logger = new Logger(IngestooorService.name);

    @RabbitSubscribe({name: "transaction"})
    public async receiveTransaction(tx: Transaction) {
        this.logger.log("receiveTransaction");
        await new Promise(resolve => setTimeout(resolve, 10000));
        this.logger.log("receiveTransaction fin");
    }
    
    @RabbitSubscribe({name: "instruction"})
    public async receiveInstruction(msg: {}) {
        this.logger.log("receiveInstruction");
        await new Promise(resolve => setTimeout(resolve, 10000));
        this.logger.log("receiveInstruction fin");
    }
    
    @RabbitSubscribe({name: "account"})
    public async receiveAccount(msg: {}) {
        this.logger.log("receiveAccount");
        await new Promise(resolve => setTimeout(resolve, 10000));
        this.logger.log("receiveAccount fin");
    }
}