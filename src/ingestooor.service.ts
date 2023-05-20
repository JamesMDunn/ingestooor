import { Injectable, Logger } from "@nestjs/common";
import { RabbitSubscribe } from "@golevelup/nestjs-rabbitmq";
import { ConsumeMessage } from "amqplib";

import { Account, Instruction, Transaction } from "@lib/ingestor-sdk";

import { ParserManager } from "./parser_lookup";

@Injectable()
export class IngestooorService {
    constructor(private parserManager: ParserManager) {}
    private logger: Logger = new Logger(IngestooorService.name);

    @RabbitSubscribe({name: "transaction"})
    public async receiveTransaction(tx: Transaction, amqpMsg: ConsumeMessage) {
        this.logger.verbose("receiveTransaction");

        const parsers = await this.parserManager.getByTransaction(tx);
        this.logger.verbose(`parsers for tx ${tx.transaction.signatures[0]}: ${parsers.map(a => `${a.group}:${a.name}`).join(", ")}`);
        const msg = createTxMessage(tx);
        const data = parsers.flatMap(async (a) => a.processTransaction(msg));
        // await dataWriter.write(data);

        this.logger.verbose("receiveTransaction fin");
    }
    
    @RabbitSubscribe({name: "instruction"})
    public async receiveInstruction(ix: Instruction, amqpMsg: ConsumeMessage) {
        this.logger.verbose("receiveInstruction");

        const parsers = await this.parserManager.getByInstruction(ix);
        this.logger.verbose(`parsers for ix ${ix.program} slot ${ix.slot}: ${parsers.map(a => `${a.group}:${a.name}`).join(", ")}`);
        const msg = createIxMessage(ix);
        const data = parsers.flatMap(async (a) => a.processInstruction(msg));
        // await dataWriter.write(data);

        this.logger.verbose("receiveInstruction fin");
    }
    
    @RabbitSubscribe({name: "account"})
    public async receiveAccount(acct: Account, amqpMsg: ConsumeMessage) {
        this.logger.verbose("receiveAccount");

        const parsers = await this.parserManager.getByAccount(acct);
        this.logger.verbose(`parsers for acct ${acct.key} slot ${acct.slot}: ${parsers.map(a => `${a.group}:${a.name}`).join(", ")}`);
        const msg = createAcctMessage(acct);
        const data = parsers.flatMap(async (a) => a.processAccount(msg));
        // await dataWriter.write(data);

        this.logger.verbose("receiveAccount fin");
    }
}

function createTxMessage(tx: Transaction) {
    return {
        transaction: tx,
        //TODO: implement
        getAccountsDataBefore: async () => [],
        getAccountsDataAfter: async () => [],
    };
}

function createIxMessage(ix: Instruction) {
    return {
        instruction: ix,
        //TODO: implement
        getAccountsDataBefore: async () => [],
        getAccountsDataAfter: async () => [],
    };
}

function createAcctMessage(acct: Account) {
    return {
        account: acct,
    };
}
