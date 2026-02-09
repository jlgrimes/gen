import { query } from './agent';

export { query } from './agent';
export type { AgentResponse, ScoreDocument } from './types';

// CLI interface for testing
async function main() {
  const userQuery = process.argv.slice(2).join(' ');

  if (!userQuery) {
    console.log('Usage: bun run src/index.ts "I want to play Fly Me to the Moon on trumpet"');
    console.log('');
    console.log('Examples:');
    console.log('  bun run src/index.ts "What jazz songs do you have?"');
    console.log('  bun run src/index.ts "I want to play Star Wars on clarinet"');
    console.log('  bun run src/index.ts "Show me some classical piano pieces"');
    process.exit(1);
  }

  console.log(`\n[gen-ai] Query: "${userQuery}"\n`);

  try {
    const response = await query(userQuery);

    console.log('\n--- Response ---\n');
    console.log(response.message);

    if (response.score) {
      console.log('\n--- Score ---\n');
      console.log(`Title: ${response.score.title}`);
      console.log(`Composer: ${response.score.composer}`);
      console.log(`Instrument: ${response.score.instrument}`);
      console.log('\nContent:');
      console.log(response.score.content);
    }

    if (response.options) {
      console.log('\n--- Available Scores ---\n');
      for (const score of response.options) {
        console.log(`- ${score.title} by ${score.composer} (${score.category})`);
      }
    }
  } catch (error) {
    console.error('Error:', error);
    process.exit(1);
  }
}

main();
