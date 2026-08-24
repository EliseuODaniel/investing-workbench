export async function loadRunAndNavigate(
  runId: string,
  loadRun: (runId: string) => Promise<void>,
  navigate: (section: 'simulate') => void
) {
  await loadRun(runId);
  navigate('simulate');
}
