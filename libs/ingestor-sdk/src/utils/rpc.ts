import type { AccountInfo, ParsedAccountData } from "@solana/web3.js";
import { Connection, PublicKey } from "@solana/web3.js";

import type { BaseCache } from "../types/cache";

export async function getMintDecimals(mint: string, cache: BaseCache) {
  const key = `common:mint:${mint}:decimals`;
  let dec = await cache.get(key);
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
    await cache.set(key, dec);
  }
  return parseInt(dec);
}
