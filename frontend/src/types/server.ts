/** Server-owned contracts generated from FastAPI's canonical OpenAPI document. */

import type { components, paths } from './generated-api';

export type ServerSchema<Name extends keyof components['schemas']> =
  components['schemas'][Name];

export type ServerConfigInfo = ServerSchema<'ConfigInfo'>;
export type ServerSystemStatus = ServerSchema<'SystemStatusModel'>;
export type ServerBacktestRequest = ServerSchema<'BacktestRequest'>;
export type ServerBacktestResponse = ServerSchema<'BacktestResponse'>;
export type ServerBacktestJob = ServerSchema<'BacktestJobModel'>;
export type ServerPairsBacktestJob = ServerSchema<'PairsBacktestJobModel'>;
export type ServerPairsBacktestRequest = ServerSchema<'PairsBacktestRequestModel'>;
export type ServerPairsBatchRequest = ServerSchema<'PairsBatchRequestModel'>;

export type ApiPaths = paths;
