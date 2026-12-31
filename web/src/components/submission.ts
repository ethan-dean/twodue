import { State } from '../core/state';
import { errorMessagePure } from '../services/api';

export class Submission {
  readonly isSubmitting = new State(false);
  readonly error = new State('');

  isAllowed(problem: string): boolean {
    this.error.write(problem);
    return problem === '';
  }

  async submit(action: () => Promise<void>): Promise<void> {
    if (this.isSubmitting.read()) return;
    this.isSubmitting.write(true);
    this.error.write('');
    try {
      await action();
    } catch (failure) {
      this.error.write(errorMessagePure(failure));
    } finally {
      this.isSubmitting.write(false);
    }
  }
}
