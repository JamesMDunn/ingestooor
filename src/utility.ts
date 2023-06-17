import { AmqpConnection } from "@golevelup/nestjs-rabbitmq";
import type { Utility } from "@lib/ingestor-sdk";
import { BaseCache } from "@lib/ingestor-sdk";
import { Injectable } from "@nestjs/common";
import { ConfigService } from "@nestjs/config";
import type { AccountInfo, ParsedAccountData } from "@solana/web3.js";
import { Connection, PublicKey } from "@solana/web3.js";

/// a class to provide common utility functions to parsers
@Injectable()
export class EngineUtility implements Utility {
  constructor(
    private amqpConnection: AmqpConnection,
    private rpcConnection: Connection,
    private config: ConfigService,
    private cache: BaseCache,
  ) {}

  async getMintDecimals(mint: string): Promise<number> {
    const key = `common:mint:${mint}:decimals`;
    let dec = await this.cache.get(key);
    if (!dec) {
      const rpcUrl = process.env.RPC_URL;
      if (!rpcUrl) {
        throw new Error("RPC_URL is not set");
      }
      const con = new Connection(rpcUrl);
      const info = await con.getParsedAccountInfo(new PublicKey(mint));
      dec = (info?.value as AccountInfo<ParsedAccountData>).data?.parsed?.info?.decimals;
      if (!dec) {
        throw new Error(`Failed to get decimals for mint ${mint}`);
      }
      await this.cache.set(key, dec);
    }
    return parseInt(dec);
  }
}
