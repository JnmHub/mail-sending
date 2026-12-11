-- schema v13 · 手动钱包分组锁定：自动归并不再动这些钱包
CREATE TABLE IF NOT EXISTS ops_wallet_locks (
  wallet_key TEXT PRIMARY KEY,
  created_at REAL NOT NULL
);
