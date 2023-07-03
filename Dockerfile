FROM node:18-alpine3.17 as build_image

# RUN apk update && apk upgrade && \
#     apk add \
#     bash \
#     git \
#     openssh \
#     py3-pip \
#     shadow \
#     alpine-sdk \
#     && rm -rf /var/cache/apk/*

RUN npm i -g pnpm@^7

ARG NPM_TOKEN
ENV NPM_TOKEN=${NPM_TOKEN}

FROM build_image as development-build
WORKDIR /usr/app

FROM node:18-alpine3.17 as development
RUN apk update && apk add zstd
WORKDIR /usr/app

FROM build_image as production-build
RUN apk update && apk add zstd
WORKDIR /usr/app
COPY . .
RUN pnpm install --frozen-lockfile

ARG NODE_ENV=production
ENV NODE_ENV=${NODE_ENV}

RUN npx nest build && \
    rm -rf node_modules && \
    pnpm install --production --prefer-offline

FROM node:18-alpine3.17 as production
EXPOSE 3000
RUN apk update && apk add zstd
WORKDIR /usr/app
COPY --from=production-build /usr/app/node_modules ./node_modules
COPY --from=production-build /usr/app/dist ./dist
