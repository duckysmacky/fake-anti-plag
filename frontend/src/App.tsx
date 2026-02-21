import React,{ useRef, useState, type ChangeEventHandler } from "react";
import "./App.css";
import { api } from "./api";
import ReactConfetti from "react-confetti";

function App() {
  const inputRef = useRef<HTMLInputElement>(null)
  const [loading, setLoading] = useState(false)
  const [score, setScore] = useState<number|undefined>()

  const handleFileSelect: ChangeEventHandler<HTMLInputElement> = async (e) => {
    try {
      console.log('select')
      setLoading(true)
    const file = e.target.files?.[0]
    if (!file) return
    const formData = new FormData()
    formData.append(file.name, file)
    const response = await api.post<{score:number}>('/upload', formData, {
      headers: {
        "Content-Type": 'multipart/form-data'
      }
    })
    
    await new Promise(res =>setTimeout(res, 15 * 1000)) 
    if (response?.data) {
    const {score} = response.data;
  setScore(score)
  }
  }catch {
    alert('Произошла какая-то непредвиденная херня :(')
  }finally {
      setLoading(false)
    }
  }

  const handleClick = ()=> inputRef.current?.click()

  return <main>
  {score ? <>
  <ReactConfetti friction={1} style={{width: '100%', height: '100%'}} />
  <h1 className="score">{score || 50} % АХУЕННО
  </h1> 
  </>
  :<><img className="banner" src="https://upload.wikimedia.org/wikipedia/en/thumb/6/61/Vault_Boy_artwork.png/250px-Vault_Boy_artwork.png" alt="" />
  <h2>АНТИПЛАГИАТ С БАЗОЙ ДАННЫХ ОБЪЕМОМ 
    <br />
   <span className="title-accent">100+ ТРЛД ТЕРАБАЙТ</span></h2>
  <input ref={inputRef} className="file-input" type="file" onChange={handleFileSelect} accept=".pdf, .txt, .rtf, .doc, .docx" />
    <button onClick={handleClick}>{loading ? <div className="loader white"/> :'загрузить файл'}</button>
    {loading && <p className="loading-text">Думаем... Анализируем... Смотрим... Проходимся по базам... Сверяем контрольные суммы... Проводим касательную... Зарабатываем миллионы... Готовим результаты...</p>}</>}
  </main>;
}

export default App;
