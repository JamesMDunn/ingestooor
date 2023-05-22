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

```bash

`./run.sh`

```

You can also give `./run.sh` the "refresh" arg to tell it to recreate the containers and volumes. This is needed when editing sql in particular. That will wipe any data in tsdb and redis tho, which is likely fine.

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