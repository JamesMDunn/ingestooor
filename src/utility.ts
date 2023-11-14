import { AmqpConnection } from "@golevelup/nestjs-rabbitmq";
import type { Utility } from "@lib/ingestor-sdk";
import { BaseCache, stringify } from "@lib/ingestor-sdk";
import { Injectable, Logger } from "@nestjs/common";
import { ConfigService } from "@nestjs/config";
import type { AccountInfo, ParsedAccountData } from "@solana/web3.js";
import { Connection, PublicKey } from "@solana/web3.js";
import { getMultipleAccounts } from "@stepfinance/common";

import { DatabaseService } from "./database_service";

/// a class to provide common utility functions to parsers
@Injectable()
export class EngineUtility implements Utility {
  private logger: Logger = new Logger(EngineUtility.name);

  constructor(
    private amqpConnection: AmqpConnection,
    private rpcConnection: Connection,
    private config: ConfigService,
    private cache: BaseCache,
    private db: DatabaseService,
  ) {}

  async getMintDecimals(mint: string): Promise<number> {
    const key = `common:mint:${mint}:decimals`;
    let dec = await this.cache.get(key);
    if (!dec) {
      const info = await this.rpcConnection.getParsedAccountInfo(new PublicKey(mint));
      dec = (info?.value as AccountInfo<ParsedAccountData>).data?.parsed?.info?.decimals;
      if (dec === undefined || dec === null) {
        this.logger.error(`Failed to get decimals for mint ${mint}. info is ${stringify(info)}`);
        throw new Error(`Failed to get decimals for mint ${mint}`);
      }
      await this.cache.set(key, dec);
    }
    return parseInt(dec);
  }

  async resolveProgramId(programPubkey: string, programName: string): Promise<number> {
    const key = `common:program:${programPubkey}:id`;
    let id = await this.cache.get(key);
    if (!id) {
      const statementName = "resolve_program";
      const statement = `select ${this.db.schemaName}.resolve_program($1, $2)`;
      //get or insert from db
      const result = await this.db.pool.query({
        name: statementName,
        text: statement,
        values: [programPubkey, programName],
        rowMode: "array",
      });
      if (!result?.rows[0]) {
        throw Error("Failed to resolve program id");
      }
      id = result.rows[0][0]?.toString();
      await this.cache.set(key, id);
    }
    return parseInt(id);
  }

  async getMultipleAccounts(keys: string[]): Promise<{
    keys: string[];
    array: AccountInfo<Buffer>[];
  }> {
    return await getMultipleAccounts(this.rpcConnection, keys, "confirmed");
  }
}
