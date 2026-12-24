/** ヘルプの中の1かたまり */
export type Block =
  | { p: string }
  | { h: string }
  | { note: string }
  | { steps: [string, string][] }
  | { colors: ["original" | "live" | "warn", string][] }
  | { table: [string, string][] }
  /** 窓の見取り図 */
  | { map: true }
  /** キーの一覧 */
  | { keys: true };
