import fs from 'node:fs';
import path from 'node:path';

const plain = (text) => (text ?? '').replace(/\u001b\[[0-9;]*m/g, '');

export default class ChangeproofReporter {
  constructor(options) {
    this.outputFile = options.outputFile;
    this.root = options.root;
    this.tests = [];
  }

  onTestEnd(test, result) {
    const titles = [test.title];
    for (let suite = test.parent; suite && suite.type === 'describe'; suite = suite.parent) titles.unshift(suite.title);
    this.tests.push({
      project: test.parent.project()?.name ?? '',
      file: path.relative(this.root, test.location.file).split(path.sep).join('/'),
      titles,
      status: result.status,
      start: result.startTime.getTime(),
      duration: result.duration,
      error: plain(result.error?.message) || null,
      steps: result.steps
        .filter((step) => step.category === 'test.step')
        .map((step) => ({ title: step.title, start: step.startTime.getTime(), duration: step.duration, error: plain(step.error?.message) || null })),
      attachments: result.attachments.filter((a) => a.path).map((a) => ({ name: a.name, path: a.path, contentType: a.contentType })),
    });
  }

  onEnd() {
    fs.writeFileSync(this.outputFile, JSON.stringify(this.tests, null, 1));
  }

  printsToStdio() {
    return false;
  }
}
