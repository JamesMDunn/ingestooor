import type { Column, QueryRowFromColumns, Schema } from "@lib/ingestor-sdk";
import type { ILogger } from "@lib/ingestor-sdk/types/log";
import { Injectable, Logger } from "@nestjs/common";

import { DatabaseService } from "./database_service";

@Injectable()
export class DataWriter {
  constructor(private db: DatabaseService) {}

  logger: ILogger = new Logger(DataWriter.name);

  async writeData(blockTime: Date, data: Map<Schema<Column[]>, QueryRowFromColumns<Column[]>[]>) {
    this.logger.verbose("writeData");

    for (const [schema, rows] of data.entries()) {
      this.logger.debug(`inserting ${schema.tableName}, rows ${rows.length}`);

      //prepare statement
      const statementName = `datawriter-${schema.tableName}-insert`;

      const insertProcName = schema.insertProcName ?? `${this.db.schemaName}.fn_insert_${schema.tableName}`;
      const statement = `call ${insertProcName}($1)`;
      this.logger.debug(`${statementName}, ${statement}`);
      const con = await this.db.pool.connect();
      try {
        // await con.query('BEGIN');

        const rowsString = rows.map((a) => DataWriter.generateQueryRow([blockTime, ...a]));
        // this.logger.debug(`rowsString: ${rowsString}`);

        await con.query({
          name: statementName,
          text: statement,
          values: [rowsString],
        });

        // this.logger.debug(`inserted ${schema.tableName}, rows ${rows.length}`);

        // await con.query('COMMIT');
      } catch (err) {
        this.logger.error(`query error: ${err}`);
        // try {
        //     await con.query('ROLLBACK');
        // } catch (err2) {
        //     this.logger.error(`error rolling back: ${err2}`);
        //     //kill off the connection, could be poisoned somehow
        //     con.release(true);
        // }
        // throw err;
        continue;
      } finally {
        con.release();
      }
    }

    this.logger.verbose("writeData fin");
  }

  //formats a row of data as a postgres "type"
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  static generateQueryRow = (row: any[]) => {
    const csv = row
      .map((a) => {
        return DataWriter.generateString(a);
      })
      .join(",");
    //wrap in parens
    return `(${csv})`;
  };

  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  static generateString = (a: any): string => {
    if (a === null || a === undefined) {
      return "";
    }
    if (Number.isFinite(a)) {
      return a;
    }
    if (a instanceof Date) {
      return `"${a.toISOString()}"`;
    }
    const t = typeof a;
    if (t === "string") {
      return `"${a}"`;
    }
    if (t === "boolean") {
      return a.toString();
    }
    if (Array.isArray(a)) {
      return `"{${a.map((b) => DataWriter.generateString(b)).join(",")}}"`;
    }
    throw new Error(`unknown type ${t} with value ${a} and tostring ${a.toString()}`);
  };
}
