export type SerumIdl = {
    "version": "0.5.10",
    "name": "openbook",
    "instructions": [],
    "events": [
      {
        "name": "FillEventLog",
        "fields": [
          {
            "name": "market",
            "type": "publicKey",
            "index": false
          },
          {
            "name": "openOrders",
            "type": "publicKey",
            "index": false
          },
          {
            "name": "openOrdersOwner",
            "type": "publicKey",
            "index": false
          },
          {
            "name": "bid",
            "type": "bool",
            "index": false
          },
          {
            "name": "maker",
            "type": "bool",
            "index": false
          },
          {
            "name": "nativeQtyPaid",
            "type": "u64",
            "index": false
          },
          {
            "name": "nativeQtyReceived",
            "type": "u64",
            "index": false
          },
          {
            "name": "nativeFeeOrRebate",
            "type": "u64",
            "index": false
          },
          {
            "name": "orderId",
            "type": "u128",
            "index": false
          },
          {
            "name": "ownerSlot",
            "type": "u8",
            "index": false
          },
          {
            "name": "feeTier",
            "type": "u8",
            "index": false
          },
          {
            "name": "clientOrderId",
            "type": { option: "u64" },
            "index": false
          },
          {
            "name": "referrerRebate",
            "type": { option: "u64" },
            "index": false
          }
        ]
      }
    ]
  }

export const IDL: SerumIdl = {
  "version": "0.5.10",
  "name": "openbook",
  "instructions": [],
  "events": [
    {
      "name": "FillEventLog",
      "fields": [
        {
          "name": "market",
          "type": "publicKey",
          "index": false
        },
        {
          "name": "openOrders",
          "type": "publicKey",
          "index": false
        },
        {
          "name": "openOrdersOwner",
          "type": "publicKey",
          "index": false
        },
        {
          "name": "bid",
          "type": "bool",
          "index": false
        },
        {
          "name": "maker",
          "type": "bool",
          "index": false
        },
        {
          "name": "nativeQtyPaid",
          "type": "u64",
          "index": false
        },
        {
          "name": "nativeQtyReceived",
          "type": "u64",
          "index": false
        },
        {
          "name": "nativeFeeOrRebate",
          "type": "u64",
          "index": false
        },
        {
          "name": "orderId",
          "type": "u128",
          "index": false
        },
        {
          "name": "ownerSlot",
          "type": "u8",
          "index": false
        },
        {
          "name": "feeTier",
          "type": "u8",
          "index": false
        },
        {
          "name": "clientOrderId",
          "type": { option: "u64" },
          "index": false
        },
        {
          "name": "referrerRebate",
          "type": { option: "u64" },
          "index": false
        }
      ]
    }
  ]
}