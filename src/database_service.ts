import type { Column, QueryRowFromColumns, Schema } from "@lib/ingestor-sdk";
import type { ILogger } from "@lib/ingestor-sdk/types/log";
import { Injectable, Logger } from "@nestjs/common";
import { ConfigService } from "@nestjs/config";
import { Pool } from "pg";

@Injectable()
export class DatabaseService {

  pool: Pool;
  schemaName: string;
  private logger: ILogger = new Logger(DatabaseService.name);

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

  async testConnection() {
    this.logger.verbose("testConnection");

    try {
      const _test = await this.pool.query(`SELECT 1`);
    } catch (err) {
      this.logger.error(`postgres test connection failed: ${err}`);
      throw err;
    }
    this.logger.log(`postgres test connection success`);

    this.logger.verbose("testConnection fin");
  }

}
