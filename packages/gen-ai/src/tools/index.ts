export { getPart, getPartTool } from './getPart';
export { searchScores, searchScoresTool } from './searchScores';

import { getPartTool } from './getPart';
import { searchScoresTool } from './searchScores';

export const allTools = [getPartTool, searchScoresTool];
