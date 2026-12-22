export class Badge {
  constructor(private readonly label: string) {}

  render(): string {
    return `<b>${this.label}</b>`;
  }
}
