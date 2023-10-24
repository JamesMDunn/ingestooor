import { u64 } from "@coral-xyz/borsh";
import type { Column, ITransactionMessage, ITransactionParser, SchemaRows } from "@lib/ingestor-sdk";
import { BaseParser } from "@lib/ingestor-sdk";
import { TOKEN_PROGRAM_ID } from "@solana/spl-token";
import { XSTEP_MINT, XSTEP_PROGRAM_ID, XSTEP_TOKEN_VAULT } from "@stepfinance/common";
import BigNumber from "bignumber.js";

import {
  type MintUnderlyingsRow,
  MintUnderlyingsSchemaRows,
} from "../../../../ingestor-sdk/src/base-parsers/underlyings/schema";

function unpackMintSupply(buffer: Buffer): { supply: BigNumber } {
  return { supply: new BigNumber(u64().decode(buffer, 36).toString()) };
}

function unpackAccountValue(buffer: Buffer): BigNumber {
  return new BigNumber(u64().decode(buffer, 64).toString());
}

export class XStepStyleStakingParser extends BaseParser implements ITransactionParser {
  constructor() {
    super("xStep Style Staking", [
      {
        program: TOKEN_PROGRAM_ID.toBase58(),
      },
    ]);
  }

  async processTransaction(transaction: ITransactionMessage): Promise<SchemaRows<Column[]>[]> {
    const allData: SchemaRows<Column[]>[] = [];
    const utility = this.utility;

    if (!utility) {
      return [];
    }

    const accountsDataBefore = await transaction.getAccountsDataBefore();

    const REQUIRED_ACCOUNT_GROUPS = [
      {
        accounts: [XSTEP_TOKEN_VAULT.toBase58(), XSTEP_MINT.toBase58()],
        parentMint: XSTEP_MINT.toBase58(),
        program: XSTEP_PROGRAM_ID.toBase58(),
      },
    ];

    for (const group of REQUIRED_ACCOUNT_GROUPS) {
      const foundAccounts = accountsDataBefore.filter((a) => group.accounts.includes(a.key));

      if (foundAccounts.length === 0) {
        continue;
      }

      // non stake/unstake action
      if (foundAccounts.length !== group.accounts.length) {
        this.logger.warn("XStep Style Staking: non stake/unstake action");
        const { array } = await utility.getMultipleAccounts(group.accounts);
        // eslint-disable-next-line @typescript-eslint/no-non-null-assertion
        const vaultBuffer = array[0]!;
        // eslint-disable-next-line @typescript-eslint/no-non-null-assertion
        const mintBuffer = array[1]!;
        const { supply } = unpackMintSupply(mintBuffer.data);
        const vaultAmount = unpackAccountValue(vaultBuffer.data);
        const qtyPerOneParent = vaultAmount.div(supply).toNumber();
        // eslint-disable-next-line @typescript-eslint/no-non-null-assertion
        const underlyingMint = group.accounts[1]!;

        const data: MintUnderlyingsRow[] = [];
        data.push([group.parentMint, group.program, [underlyingMint], [qtyPerOneParent]]);

        const schemaRows = new MintUnderlyingsSchemaRows(data);
        allData.push(schemaRows as unknown as SchemaRows<Column[]>);
      } else {
        this.logger.warn("XStep Style Staking: stake/unstake action");
        const postTokenBalances = transaction.transaction.meta.postTokenBalances;

        if (!postTokenBalances) {
          this.logger.warn("postTokenBalances is undefined");
          continue;
        }

        const vaultAccountIdx = transaction.transaction.transaction.message.accountKeys.findIndex(
          (a) => a.pubkey.toBase58() === group.accounts[0],
        );

        const vaultAccount = postTokenBalances[vaultAccountIdx];

        if (!vaultAccount) {
          this.logger.warn("vaultAccount is undefined");
          continue;
        }

        const mintAccount = foundAccounts.find((a) => a.key === group.accounts[1]);

        if (!mintAccount?.data) {
          this.logger.warn("mintAccount is undefined", vaultAccount);
          continue;
        }

        const { supply } = unpackMintSupply(mintAccount.data);

        const vaultAmount = new BigNumber(vaultAccount.uiTokenAmount.uiAmount ?? 0);
        const qtyPerOneParent = vaultAmount.div(supply).toNumber();
        // eslint-disable-next-line @typescript-eslint/no-non-null-assertion
        const underlyingMint = group.accounts[1]!;

        const data: MintUnderlyingsRow[] = [];
        data.push([group.parentMint, group.program, [underlyingMint], [qtyPerOneParent]]);

        this.logger.warn("data", data);

        const schemaRows = new MintUnderlyingsSchemaRows(data);
        allData.push(schemaRows as unknown as SchemaRows<Column[]>);
      }
    }

    return allData;
  }
}
