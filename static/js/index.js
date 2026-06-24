function showStep(n) {
  for (let i = 1; i <= 2; i++) {
    document.getElementById(`step${i}`).style.display = i === n ? "block" : "none";
  }
}

let currentVidId = null;

document.addEventListener("DOMContentLoaded", () => {

// document.getElementById("preview-left").src = `/frames?id=129&name=frame_1.png`;
document.getElementById("preview").src = `/frames?id=129&name=frame_2.png`;
// document.getElementById("preview-right").src = `/frames?id=129&name=frame_3.png`;
showStep(2);

document.getElementById("load-form").addEventListener("submit", (e) => {
  e.preventDefault();
  const url = document.getElementById("video-url").value;

  document.getElementById("modal").style.display = "block";
  document.getElementById("dampner").style.display = "block";
  document.getElementById("log").innerHTML = "";
  showStep(1);

  const evtSource = new EventSource(`/upload/start?url=${encodeURIComponent(url)}`);

  const close = document.getElementById("close_modal");

  close.addEventListener("click", function (e) {
    evtSource.close()
    document.getElementById("modal").style.display = "none";
    document.getElementById("dampner").style.display = "none";
  } )

  evtSource.onmessage = (e) => {
    if (e.data.startsWith("VID_ID:")) {
      currentVidId = e.data.replace("VID_ID:", "");
      return;
    }
    if (e.data === "DONE") {
        console.log("FINISHED");
      evtSource.close();
      document.getElementById("preview").src = `/frames?id=${currentVidId}&name=frame_1.png`;
      showStep(2);
      return;
    }
    document.getElementById("log").innerHTML = `<div>${e.data}</div>`;
  };
});

const slider = document.getElementById("preview-slider");

slider.addEventListener("input", () => {
  document.getElementById("preview").src = `/frames?id=129&name=frame_${slider.value}.png`;
});
});

function update_slider(amount) {
  console.log("Changed");
  document.getElementById("preview").src = `/frames?id=129&name=frame_${amount}.png`;
}