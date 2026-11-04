/**
 * Simulation helper for NotchForYou.
 * Sends simulated agent events to the local NotchForYou agent server (port 47821).
 *
 * Usage:
 *   node scripts/simulate-agent.cjs
 */
const http = require('http');

const PORT = 47821;
const SESSION_ID = 'simulated-claude-' + Math.floor(Math.random() * 1000);
const CWD = process.cwd();

function sendHook(payload) {
  return new Promise((resolve, reject) => {
    const data = JSON.stringify(payload);
    const req = http.request(
      {
        hostname: '127.0.0.1',
        port: PORT,
        path: '/hook',
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          'Content-Length': Buffer.byteLength(data),
        },
      },
      (res) => {
        let body = '';
        res.on('data', (c) => (body += c));
        res.on('end', () => resolve(body ? JSON.parse(body) : {}));
      }
    );
    req.on('error', (err) => reject(err));
    req.write(data);
    req.end();
  });
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function main() {
  console.log('🤖 NotchForYou Agent Simulation Tool');
  console.log(`Connecting to local hook server at http://127.0.0.1:${PORT}/hook ...`);

  try {
    // 1. Session start
    console.log('\n[1/5] Starting Agent Session...');
    await sendHook({
      session_id: SESSION_ID,
      hook_event_name: 'SessionStart',
      cwd: CWD,
    });
    console.log('✔ Session initialized.');
    await sleep(1500);

    // 2. User prompt submit
    console.log('\n[2/5] User submits prompt: "Review and polish all live animations for Apple HIG"');
    await sendHook({
      session_id: SESSION_ID,
      hook_event_name: 'UserPromptSubmit',
      cwd: CWD,
      prompt: 'Review and polish all live animations for Apple HIG',
    });
    console.log('✔ Check the Notch: Agent bubble should now appear on the right side!');
    await sleep(3000);

    // 3. PreToolUse
    console.log('\n[3/5] Agent executes tool: "Running test suite on codebase"');
    await sendHook({
      session_id: SESSION_ID,
      hook_event_name: 'PreToolUse',
      tool_name: 'Bash',
      tool_input: { command: 'npm test' },
    });
    console.log('✔ Tool execution streamed to notch chat transcript.');
    await sleep(3500);

    // 4. Permission request with interactive question
    console.log('\n[4/5] Agent asks question in Notch (Interactive Question Card)...');
    const questionPromise = sendHook({
      session_id: SESSION_ID,
      hook_event_name: 'PermissionRequest',
      tool_name: 'AskUserQuestion',
      tool_input: {
        questions: [
          {
            question: 'How do the live animations look in your notch?',
            options: [
              { label: 'Pixel Perfect & Apple Smooth' },
              { label: 'Needs further tuning' }
            ],
            multiSelect: false,
          },
        ],
      },
    });

    console.log('👉 Click on the Agent bubble -> "Chat" to view the live transcript and answer the question!');
    console.log('Waiting for your decision in the notch (or auto-completes in 20s)...');

    const timeoutPromise = sleep(20000).then(() => ({ continue: true }));
    await Promise.race([questionPromise, timeoutPromise]);

    // 5. Completion
    console.log('\n[5/5] Agent completes task.');
    await sendHook({
      session_id: SESSION_ID,
      hook_event_name: 'Stop',
      last_assistant_message: 'All Apple design standards, continuous curvature ears, and fluid springs verified successfully!',
    });
    console.log('🎉 Simulation complete! Agent chat transcript contains full history.');
  } catch (err) {
    if (err.code === 'ECONNREFUSED') {
      console.error('\n❌ Could not connect to NotchForYou on port 47821.');
      console.error('Make sure NotchForYou is running first (`npm run dev`)!');
    } else {
      console.error('\n❌ Error during simulation:', err.message);
    }
  }
}

main();

