import "./App.css";

const rand = (from: number, to: number) => {
  return Math.floor(Math.random() * (to - from + 1)) + from;
};

const num = rand(85, 100);

function App() {
  return <>{num}</>;
}

export default App;
