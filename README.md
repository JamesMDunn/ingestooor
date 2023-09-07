# Environment Setup

1. Install Node
2. Install PNPM (https://pnpm.io/installation)
3. Copy `env.example` to `.env` and add your rabbit connection string and name in debug_user
   ```

# Quickstart

```bash
git clone https://github.com/step-finance/step-ingestooor

cd step-ingestooor
```

```bash

pnpm install

```

Edit `.env` as appropriate.  Needs rabbit user/pass, rpc token, and and specific settings you want

**NOTE: running the command below expects a valid postgres database in the `.env`. This repo no longer starts a `tsdb` instance - you should run that seperately from the [step-tsdb repo](https://github.com/step-finance/step-tsdb).**


```bash

`./run.sh`

```

You can also give `./run.sh` the `r` arg to tell it to recreate the containers and volumes. This is needed when editing sql in particular. That will wipe any data in tsdb and redis tho, which is likely fine.

# Debugging

When debugging the application being paused on a breakpoint seems to upset the Rabbit connection, often killing it and requiring you to restart the application to get it working again.  This is an annoyance that I haven't found a fix for.

## Cache

Redis Commander runs on port 8081 while running local.  So you can hit http://localhost:8081 to browse the cache.

# Linting

To preview linting changes

```bash

pnpm lint

```

To fix all lint issues

```bash

pnpm lint-fix

```

To fix lint issues for files only in the git diff

```bash
pnpm lint-diff-fix
```

# Developing Parsers

## Getting Started

- Take a look at other parsers to get an idea of how to use the constructor and such.
- You can implement only ITransactionParser right now.
- The tx passed to you has methods to get all of its accounts and their full state if you need.  You should not call back to the RPC node.
- You must minimize HTTP calls or other native blocking calls. Get creative, but blocking during transaction processing is a huge hit. Cache everything you can.
- There is a cache and utility object provided to you (this.X). Use it.

## Best Practices

### Caching

- Don't cache huge json maps that you later want to look things up in.  Instead, cache each key by itself.
- Use prefixes for your keys. I debated having this functionality done automatically but decided against. (you might want to share keys with other parsers, and this would just make that hard)

# Future Improvements

## Incoming Messages

### Account data

Currently the fetching of accounts for a tx is done async back to the rpc.  This should change to have the geyser node send the data. This is a ticket and should be done shortly.

## Data access

### Queue writes

Currently all db writes happen for each tx independently. The datawriter could internally queue up writes for a second or two and then flush them at the same time. **write calls should still be held back via a promise until the actual write happens** since the ack of the message should not happen unless the write does.

## Logging

### Lazy

I hate loggers that don't allow lazy execution based on enabled level.  Add version of logger methods that accept a `() => string` and only call the lambda when logging is enabled for that level.  [See docs for how to test if enabled](https://github.com/nestjs/nest/blob/master/packages/common/services/logger.service.ts#LL292C11-L292C11).

There's a large performance difference between:

``logger.verbose(`market data: ${stringify(market)}`);``

and

``logger.verbose(() => `market data: ${stringify(market)}`);``

## Caching
 
 ### Support mget and mset.

 When a parser needs to cache a lot of keys, or lookup multiple, it would be more efficient to have mset and mget.

 ### Support "no memory cache" option

 Parsers may need to cache a large dataset as a lot of keys. Perhaps even thousands. Our caching component should allow a parser to **not** use the in-memory cache in these cases.

## Parsing

### Generic IDL parser

Would love to have a layout parser that accepted some custom format of json, or an anchor idl, and decoded to an object.  This would have to build buffer layouts on the fly and cache them.