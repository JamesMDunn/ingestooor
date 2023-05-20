import { Inject, Injectable, Logger } from "@nestjs/common";

import { Account, IAccountParser, ICache, IInstructionParser, IParser, ITransactionParser, Instruction, Transaction } from "@lib/ingestor-sdk";
import { ALL_PARSERS } from "@lib/parsers";

@Injectable()
export class ParserManager {
    private logger: Logger = new Logger(ParserManager.name);
    private allParsers: IParser[];
    private txParsers: ITransactionParser<any>[];
    private ixParsers: IInstructionParser<any>[];
    private acctParsers: IAccountParser<any>[];
    private txProgramParserMap: Map<string, ITransactionParser<any>[]>;
    private ixProgramParserMap: Map<string, IInstructionParser<any>[]>;
    private acctProgramParserMap: Map<string, IAccountParser<any>[]>;

    constructor(@Inject(ICache) cache: ICache) {
        //get the parsers from our parser library
        //all parsers must have an empty constructor
        this.allParsers = ALL_PARSERS.map(a => new a());

        this.logger.log(`found ${this.allParsers.length} parsers`);
        this.logger.log(`parsers: ${this.allParsers.map(a => `${a.group}:${a.name}`).join(", ")}`);
        for (const parser of this.allParsers) {
            const parserLogger = new Logger(`${parser.group}:${parser.name}`);
            this.logger.log(`initializing ${parser.group}:${parser.name}`);
            parser.init(cache, parserLogger);
            this.logger.log(`initialized ${parser.group}:${parser.name}`);
        }

        this.txParsers = this.allParsers.filter(a => (a as any).processTransaction) as ITransactionParser<any>[];
        this.logger.log(`found ${this.txParsers.length} tx parsers`);
        this.logger.log(`tx parsers: ${this.txParsers.map(a => `${a.group}:${a.name}`).join(", ")}`);

        this.ixParsers = this.allParsers.filter(a => (a as any).processInstruction) as IInstructionParser<any>[];
        this.logger.log(`found ${this.ixParsers.length} ix parsers`);
        this.logger.log(`ix parsers: ${this.ixParsers.map(a => `${a.group}:${a.name}`).join(", ")}`);

        this.acctParsers = this.allParsers.filter(a => (a as any).processAccount) as IAccountParser<any>[];
        this.logger.log(`found ${this.acctParsers.length} acct parsers`);
        this.logger.log(`acct parsers: ${this.acctParsers.map(a => `${a.group}:${a.name}`).join(", ")}`);

        //create maps of program id to parsers
        this.txProgramParserMap = this.createProgramMap(this.txParsers) as Map<string, ITransactionParser<any>[]>;

        this.ixProgramParserMap = this.createProgramMap(this.ixParsers) as Map<string, IInstructionParser<any>[]>;
        this.acctProgramParserMap = this.createProgramMap(this.acctParsers) as Map<string, IAccountParser<any>[]>;
        this.logger.verbose(`txProgramParserMap: ${JSON.stringify(this.txProgramParserMap.entries())}`);
        this.logger.verbose(`ixProgramParserMap: ${JSON.stringify(this.ixProgramParserMap.entries())}`);
        this.logger.verbose(`acctProgramParserMap: ${JSON.stringify(this.acctProgramParserMap.entries())}`);
    }

    async getByTransaction(tx: Transaction): Promise<ITransactionParser<any>[]> {
        this.logger.verbose("getByTransaction");

        const programIds = tx.transaction.message.instructions.map(a=>a.programId.toString());
        this.logger.verbose(`programIds: ${programIds.join(", ")}`);

        const parsersToUse = this.getParsersToUse(programIds, this.txProgramParserMap);

        if (parsersToUse.length > 0) {
            this.logger.log(`found ${parsersToUse.length} parsers for tx ${tx.transaction.signatures[0]}: ${parsersToUse.map(a => `${a.group}:${a.name}`).join(", ")}`);
        } else {
            this.logger.verbose(`found ${parsersToUse.length} parsers for tx ${tx.transaction.signatures[0]}`);
        }

        this.logger.verbose("getByTransaction fin");
        return parsersToUse as ITransactionParser<any>[];
    }

    async getByInstruction(ix: Instruction): Promise<IInstructionParser<any>[]> {
        this.logger.verbose("getByInstruction");

        const parsersToUse = this.getParsersToUse([ix.program], this.ixProgramParserMap);
        
        if (parsersToUse.length > 0) {
            this.logger.log(`found ${parsersToUse.length} parsers for ix ${ix.program} slot ${ix.slot}: ${parsersToUse.map(a => `${a.group}:${a.name}`).join(", ")}`);
        } else {
            this.logger.verbose(`found ${parsersToUse.length} parsers for ix ${ix.program} slot ${ix.slot}`);
        }

        this.logger.verbose("getByInstruction fin");
        return parsersToUse as IInstructionParser<any>[];
    }

    async getByAccount(acct: Account): Promise<IAccountParser<any>[]> {
        this.logger.verbose("getByAccount");

        const parsersToUse = this.getParsersToUse([acct.owner], this.acctProgramParserMap);
        
        if (parsersToUse.length > 0) {
            this.logger.log(`found ${parsersToUse.length} parsers for acct ${acct.key} owned by ${acct.owner} in slot ${acct.slot}: ${parsersToUse.map(a => `${a.group}:${a.name}`).join(", ")}`);
        } else {
            this.logger.verbose(`found ${parsersToUse.length} parsers for acct ${acct.key} owned by ${acct.owner} in slot ${acct.slot}`);
        }

        this.logger.verbose("getByAccount fin");
        return parsersToUse as IAccountParser<any>[];
    }

    //create a map of program id to parsers
    //using the filter.  if filter becomes more complex
    //then this will need to be updated
    createProgramMap(parsers: IParser[]): Map<string, IParser[]> {
        const map = new Map<string, Set<IParser>>();
        for (const parser of parsers) {
            const pids = parser.filters.map(a => a.program);
            for (const pid of pids) {
                if (map.has(pid)) {
                    map.get(pid)!.add(parser);
                } else {
                    const s = new Set<IParser>();
                    s.add(parser);
                    map.set(pid, s);
                }
            }
        }

        const retVal = new Map<string, IParser[]>();
        for (const [key, value] of map.entries()) {
            const values = Array.from(value.values());
            retVal.set(key, values);
        }
        return retVal;
    }

    //shared logic for finding parsers in the map
    getParsersToUse(programIds: string[], programParserMap: Map<string, IParser[]>): IParser[] {
        const parsersToUse = new Set<IParser>();
        for (const pid of programIds) {
            if (programParserMap.has(pid)) {
                const parsers = programParserMap.get(pid)!;
                for (const parser of parsers) {
                    parsersToUse.add(parser);
                }
            }
        }
        return Array.from(parsersToUse.values());
    }
}