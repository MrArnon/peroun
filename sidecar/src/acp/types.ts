// The spec's Limits table, row by row; lanes import these and never restate a number or a line.

export type {
  AgentDescription,
  AgentLaunch,
  AgentMode,
  AuthMethod,
  ConfigOption,
  ConfigValue,
  Feature,
  ListedSession,
  Listing,
  PlanEntry,
  ProcessReport,
} from "../protocol.js";

export const MAX_MESSAGE_BYTES = 8_388_608;
export const MAX_PENDING_WRITE_BYTES = 16_777_216;
export const STDERR_RING_BYTES = 262_144;
export const STDERR_TAIL_CHARS = 2_000;
export const MAX_MALFORMED_LINES = 100;
export const MAX_EVENT_BYTES = 8_388_608;
export const MAX_PERIOD_EVENT_BYTES = 67_108_864;
export const MAX_PERIOD_EVENTS = 10_000;
export const MAX_CHUNK_CHARS = 1_048_576;
/** Agent, thought and user text. */
export const MAX_PERIOD_TEXT_BYTES = 4_194_304;
export const MAX_PERIOD_TOOL_CALLS = 2_000;
/** Open calls' diffs, raw input and results. */
export const MAX_PERIOD_TOOL_STATE_BYTES = 33_554_432;
export const MAX_TOOL_UPDATES_PER_CALL = 100;
export const MAX_TOOL_ID_CHARS = 128;
export const MAX_TITLE_CHARS = 500;
export const MAX_TOOL_CONTENT_ITEMS = 64;
export const MAX_DIFF_BYTES = 2_097_152;
export const MAX_CALL_DIFF_BYTES = 3_145_728;
export const MAX_LOCATIONS = 50;
export const MAX_PATH_CHARS = 4_096;
export const MAX_RAW_INPUT_CHARS = 65_536;
export const MAX_RESULT_CHARS = 65_536;
export const MAX_PLAN_ENTRIES = 200;
export const MAX_PLAN_ENTRY_CHARS = 1_000;
export const MAX_COMMANDS = 500;
export const MAX_COMMAND_NAME_CHARS = 100;
export const MAX_COMMAND_DESCRIPTION_CHARS = 500;
export const MAX_COMMAND_HINT_CHARS = 200;
export const MAX_MODES = 50;
export const MAX_MODE_ID_CHARS = 64;
export const MAX_MODE_NAME_CHARS = 100;
export const MAX_MODE_DESCRIPTION_CHARS = 500;
export const MAX_OPTIONS = 50;
export const MAX_OPTION_VALUES = 200;
export const MAX_OPTION_ID_CHARS = 200;
export const MAX_OPTION_VALUE_CHARS = 200;
export const MAX_OPTION_NAME_CHARS = 200;
export const MAX_OPTION_DESCRIPTION_CHARS = 500;
export const MAX_AUTH_METHODS = 10;
export const MAX_AUTH_METHOD_ID_CHARS = 64;
export const MAX_AUTH_METHOD_NAME_CHARS = 100;
export const MAX_AUTH_METHOD_DESCRIPTION_CHARS = 500;
export const MAX_PERMISSION_OPTIONS = 10;
export const MAX_PERMISSION_OPTION_NAME_CHARS = 100;
export const MAX_OPEN_PERMISSIONS = 32;
export const MAX_HELD_PROMPTS = 16;
/** Held prompts' JSON, together. */
export const MAX_HELD_PROMPT_BYTES = 33_554_432;
export const MAX_NOTICE_CHARS = 2_000;
export const MAX_INFO_CHARS = 100;
export const MAX_RPC_ERROR_CHARS = 500;
export const MIN_MASKED_VALUE_CHARS = 8;
export const MAX_LISTED_SESSIONS = 5_000;
export const MAX_LIST_PAGES = 20;
export const MAX_LISTED_TITLE_CHARS = 500;
export const MAX_AGENT_PROCESSES = 16;
export const MAX_LAUNCH_ARGS = 32;
export const MAX_LAUNCH_ARG_CHARS = 1_024;
export const MAX_LAUNCH_NAME_CHARS = 100;
export const SESSION_ID = /^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$/;

/** Every kind not listed is bulk. */
export const EVENT_CLASS = {
  control: [
    "ready",
    "turnEnd",
    "error",
    "closed",
    "authRequired",
    "permissionRequest",
    "requestCancelled",
    "promptBlocked",
  ],
  state: [
    "plan",
    "configOptions",
    "agentModes",
    "models",
    "modeChanged",
    "commands",
    "contextUsage",
  ],
} as const;

export const MAX_SESSION_KEPT_BYTES =
  MAX_MESSAGE_BYTES +
  MAX_PENDING_WRITE_BYTES +
  STDERR_RING_BYTES +
  MAX_PERIOD_TEXT_BYTES +
  MAX_PERIOD_TOOL_STATE_BYTES +
  EVENT_CLASS.state.length * MAX_EVENT_BYTES +
  MAX_HELD_PROMPT_BYTES;

export const MASK = "…";

// The two shapes below match a whole run in one pass; `maskSecrets` masks inside it what the
// spec's backtracking forms would, which take quadratic time on one long run.

/** A run that may hold JSON web tokens: "eyJ" and three dot-joined parts of 8 or more. */
export const JWT_RUN = /\beyJ[A-Za-z0-9_-]*(?:\.[A-Za-z0-9_-]*)*/g;
/** A long word, masked when it holds both a digit and a letter. */
export const OPAQUE_WORD = /\b[A-Za-z0-9_-]{32,}/g;

export const TOKEN_SHAPES: readonly RegExp[] = [
  // An authorization value.
  /\b(?:bearer|basic)\s+[A-Za-z0-9._~+/=-]{8,}/gi,
  JWT_RUN,
  // A URL's password.
  /(?<=:\/\/[^\s:@/]{1,256}:)[^\s@/]{1,256}(?=@)/g,
  /(?<=(?:token|secret|password|passwd|api_?key|auth_?key|credential)[A-Za-z0-9_]*["']?\s{0,4}[:=]\s{0,4}["']?)[^\s"',;]{8,}/gi,
  OPAQUE_WORD,
];

export const SIDECAR_LOADER_VARS = [
  "NODE_OPTIONS",
  "NODE_PATH",
  "NODE_REPL_EXTERNAL_MODULE",
  "NODE_PRESERVE_SYMLINKS",
  "NODE_PRESERVE_SYMLINKS_MAIN",
  "NODE_ICU_DATA",
  "NODE_V8_COVERAGE",
  "NODE_COMPILE_CACHE",
  "LD_PRELOAD",
  "LD_LIBRARY_PATH",
  "LD_AUDIT",
  "DYLD_INSERT_LIBRARIES",
  "DYLD_LIBRARY_PATH",
  "DYLD_FRAMEWORK_PATH",
  "DYLD_FALLBACK_LIBRARY_PATH",
] as const;

export const AGENT_ENV_PREFIX = "PEROUN_AGENT_ENV_";

export const AUTH_STATUS_TIMEOUT_MS = 30_000;
export const LOGOUT_TIMEOUT_MS = 30_000;

export const TIMEOUTS_MS = {
  initialize: 30_000,
  newSession: 60_000,
  load: 120_000,
  resume: 60_000,
  setting: 10_000,
  authenticate: 300_000,
  authStatus: AUTH_STATUS_TIMEOUT_MS,
  logout: LOGOUT_TIMEOUT_MS,
  list: 30_000,
  close: 5_000,
  cancelGrace: 10_000,
  stopStep: 1_000,
} as const;

export type Timeouts = { -readonly [K in keyof typeof TIMEOUTS_MS]: number };

export const NOT_AVAILABLE = "Not available yet";

export const TEXT = {
  tooManyAgents: "Sixteen agent programs are running; close a session first",
  busy: "The agent is busy",
  noImages: "This agent does not take images",
  cannotReopen: "This agent cannot reopen sessions; this is a new one",
  invalidSessionId: "The agent gave an invalid session id",
  replyTooLong: "The reply is too long to show in full",
  tooManyToolCalls: "The agent made more tool calls than Peroun shows at once",
  eventTooLarge: "An update from the agent was too large to show",
  overBudget: "Some updates from the agent were dropped",
  notShown: (n: number) => ` (${n} updates not shown)`,
  diffTooLarge: " (diff too large to show)",
  otherFiles: (n: number) => (n === 1 ? " (and 1 other file)" : ` (and ${n} other files)`),
  didNotStop: "The agent did not stop; it was ended",
  refused: "The agent refused",
  tokenLimit: "The agent reached its token limit",
  turnLimit: "The agent reached its turn limit",
  messageTooLarge: "The agent sent a message too large",
  malformed: "The agent sent malformed messages",
  stoppedReading: "The agent stopped reading",
  closedInput: "The agent closed its input",
  notInTime: (method: string) => `The agent did not answer ${method} in time`,
  couldNotStart: (code: string) => `Could not start the agent: ${code}`,
  exited: (code: number) => `The agent exited (code ${code})`,
  signalled: (signal: string) => `The agent was stopped (signal ${signal})`,
  version: (n: string) => `This agent speaks protocol version ${n}; Peroun speaks 1`,
  windowsUnsafe: "This agent's command cannot be run safely on Windows; choose its .exe instead",
  ownModes: "This agent uses its own modes",
  noSuchMode: "This agent has no such mode",
  noSuchOption: "This agent has no such option",
  signInFailed: (reason: string) => `Signing in did not finish: ${reason}`,
  cannotList: (reason: string) => `Could not read the agent's sessions: ${reason}`,
  cannotCheckSignIn: (reason: string) => `Could not check the sign-in: ${reason}`,
  cannotSignOut: (reason: string) => `Could not sign out: ${reason}`,
  noSuchSignIn: "This agent has no such sign-in method",
  signInInTerminal: "This sign-in method runs in a terminal",
  promptTooLarge: "The prompt is too large to send to this agent",
  noAllowOnce: "This agent offers no one-time approval for this request, so it was not allowed",
} as const;
