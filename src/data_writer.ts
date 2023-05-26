import { Column, QueryRowFromColumns, Schema } from "@lib/ingestor-sdk";
import { ILogger } from "@lib/ingestor-sdk/types/log";
import { Injectable, Logger } from "@nestjs/common";
import { ConfigService } from "@nestjs/config";
import { Pool } from "pg";

@Injectable()
export class DataWriter {
    constructor(private config: ConfigService) {
        const host = this.config.get("PG_HOST");
        if (!host) {
            throw new Error("PG_HOST not set");
        }
        const port = this.config.get("PG_PORT");
        if (!port) {
            throw new Error("PG_PORT not set");
        }
        const user = this.config.get("PG_USER");
        if (!user) {
            throw new Error("PG_USER not set");
        }
        const password = this.config.get("PG_PASSWORD");
        if (!password) {
            throw new Error("PG_PASSWORD not set");
        }
        const database = this.config.get("PG_DATABASE");
        if (!database) {
            throw new Error("PG_DATABASE not set");
        }

        this.pool = new Pool({
            host,
            port,
            user,
            password,
            database,
        });

        const schemaName = this.config.get("PG_SCHEMA");
        if (!schemaName) {
            throw new Error("PG_SCHEMA not set");
        }
        this.schemaName = schemaName;
    }

    pool: Pool;
    schemaName: string;
    logger: ILogger = new Logger(DataWriter.name);

    async testConnection() {
        this.logger.verbose("testConnection");

        try {
            const test = await this.pool.query(`SELECT 1`);
        } catch (err) {
            this.logger.error(`postgres test connection failed: ${err}`);
            throw err;
        }
        this.logger.log(`postgres test connection success`);

        this.logger.verbose("testConnection fin");
    }

    async writeData(blockTime: Date, data: Map<Schema<Column[]>, QueryRowFromColumns<Column[]>[]>) {
        this.logger.verbose("writeData");
        
        for (const [schema, rows] of data.entries()) {
            this.logger.debug(`inserting ${schema.tableName}, rows ${rows.length}`);
            
            //prepare statement
            const statementName = `datawriter-${schema.tableName}-insert`;
            const statement = `INSERT INTO ${this.schemaName}.${schema.tableName} (time, ${schema.columns.map((a) => a.name).join(", ")}) VALUES ($1, ${schema.columns.map((a, i) => `$${i + 2}`).join(", ")})`;
            this.logger.debug(`${statementName}, ${statement}`);
            const con = await this.pool.connect();
            try {
                await con.query('BEGIN');

                for (const row of rows) {
                    await con.query({
                        name: statementName,
                        text: statement,
                        values: [blockTime, ...row],
                    })
                }

                this.logger.debug(`inserted ${schema.tableName}, rows ${rows.length}`);

                await con.query('COMMIT');
            } catch (err) {
                this.logger.error(`rolling back due to error: ${err}`);
                try {
                    await con.query('ROLLBACK');
                } catch (err2) {
                    this.logger.error(`error rolling back: ${err2}`);
                    //kill off the connection, could be poisoned somehow
                    con.release(true);
                }
                throw err;
            } finally {
                con.release();
            }
        }

        this.logger.verbose("writeData fin");
    }
}