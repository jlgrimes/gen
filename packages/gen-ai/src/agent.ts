import Anthropic from '@anthropic-ai/sdk';
import { allTools, getPart, searchScores } from './tools';
import type { AgentResponse, PartResponse, PartErrorResponse, SearchResponse } from './types';

const client = new Anthropic();

const SYSTEM_PROMPT = `You are a helpful music librarian for Gen, a music notation platform. You help musicians find and retrieve sheet music.

When a user asks for a specific piece of music on their instrument, use the get_part tool to find and return it.

When a user wants to browse or explore what's available, use the search_scores tool to show them options.

Always be helpful and musical. If a piece isn't found, suggest alternatives or ask clarifying questions.

When you successfully retrieve a score, include the Gen notation content in your response so the user can use it.`;

async function executeTool(
  name: string,
  input: Record<string, unknown>
): Promise<unknown> {
  switch (name) {
    case 'get_part':
      return getPart(input.song as string, input.instrument as string);
    case 'search_scores':
      return searchScores(
        input.query as string,
        input.category as string | undefined,
        input.limit as number | undefined
      );
    default:
      throw new Error(`Unknown tool: ${name}`);
  }
}

function isPartResponse(response: unknown): response is PartResponse {
  return (
    typeof response === 'object' &&
    response !== null &&
    'song' in response &&
    'content' in response
  );
}

function isPartError(response: unknown): response is PartErrorResponse {
  return (
    typeof response === 'object' &&
    response !== null &&
    'error' in response
  );
}

function isSearchResponse(response: unknown): response is SearchResponse {
  return (
    typeof response === 'object' &&
    response !== null &&
    'hits' in response
  );
}

export async function query(userMessage: string): Promise<AgentResponse> {
  const messages: Anthropic.MessageParam[] = [
    { role: 'user', content: userMessage },
  ];

  // Initial request
  let response = await client.messages.create({
    model: 'claude-sonnet-4-20250514',
    max_tokens: 4096,
    system: SYSTEM_PROMPT,
    tools: allTools,
    messages,
  });

  // Agentic loop - keep going while model wants to use tools
  while (response.stop_reason === 'tool_use') {
    const toolUseBlocks = response.content.filter(
      (block): block is Anthropic.ToolUseBlock => block.type === 'tool_use'
    );

    const toolResults: Anthropic.ToolResultBlockParam[] = [];

    for (const toolUse of toolUseBlocks) {
      console.log(`[gen-ai] Calling tool: ${toolUse.name}`, toolUse.input);

      try {
        const result = await executeTool(toolUse.name, toolUse.input as Record<string, unknown>);
        console.log(`[gen-ai] Tool result:`, JSON.stringify(result).slice(0, 200));

        toolResults.push({
          type: 'tool_result',
          tool_use_id: toolUse.id,
          content: JSON.stringify(result),
        });
      } catch (error) {
        toolResults.push({
          type: 'tool_result',
          tool_use_id: toolUse.id,
          content: JSON.stringify({ error: String(error) }),
          is_error: true,
        });
      }
    }

    // Continue conversation with tool results
    messages.push({ role: 'assistant', content: response.content });
    messages.push({ role: 'user', content: toolResults });

    response = await client.messages.create({
      model: 'claude-sonnet-4-20250514',
      max_tokens: 4096,
      system: SYSTEM_PROMPT,
      tools: allTools,
      messages,
    });
  }

  // Extract text response
  const textBlocks = response.content.filter(
    (block): block is Anthropic.TextBlock => block.type === 'text'
  );
  const message = textBlocks.map((b) => b.text).join('\n');

  // Build response object
  const agentResponse: AgentResponse = { message };

  // Check if we got a score in the tool results
  for (const msg of messages) {
    if (msg.role === 'user' && Array.isArray(msg.content)) {
      for (const block of msg.content) {
        if (block.type === 'tool_result' && typeof block.content === 'string') {
          try {
            const result = JSON.parse(block.content);
            if (isPartResponse(result)) {
              agentResponse.score = {
                title: result.song.title,
                composer: result.song.composer,
                instrument: result.instrument,
                content: result.content,
              };
            } else if (isSearchResponse(result)) {
              agentResponse.options = result.hits;
            }
          } catch {
            // Ignore parse errors
          }
        }
      }
    }
  }

  return agentResponse;
}
