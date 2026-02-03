const esbuild = require('esbuild');
const fs = require('fs');
const path = require('path');

const isWatch = process.argv.includes('--watch');

// Copy grammar files from repo root grammar/ directory
function copyGrammarFiles() {
  const grammarDir = path.join(__dirname, '..', '..', 'grammar');

  // Copy grammar
  const grammarSrc = path.join(grammarDir, 'gen.tmLanguage.json');
  const grammarDest = path.join(__dirname, 'syntaxes', 'gen.tmLanguage.json');
  fs.mkdirSync(path.dirname(grammarDest), { recursive: true });
  fs.copyFileSync(grammarSrc, grammarDest);

  // Copy language configuration
  const configSrc = path.join(grammarDir, 'language-configuration.json');
  const configDest = path.join(__dirname, 'language-configuration.json');
  fs.copyFileSync(configSrc, configDest);

  console.log('Copied grammar files from grammar/');
}

copyGrammarFiles();

const config = {
  entryPoints: ['src/extension.ts'],
  bundle: true,
  outfile: 'dist/extension.js',
  external: ['vscode'],
  format: 'cjs',
  platform: 'node',
  target: 'node18',
  sourcemap: true,
  minify: !isWatch,
};

if (isWatch) {
  esbuild.context(config).then(ctx => {
    ctx.watch();
    console.log('Watching for changes...');
  });
} else {
  esbuild.build(config).then(() => {
    console.log('Build complete');
  });
}
