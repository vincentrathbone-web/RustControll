import { render } from 'preact';

function ClientApp() {
  return <h1>RustControll Client</h1>;
}

render(<ClientApp />, document.getElementById('app')!);
