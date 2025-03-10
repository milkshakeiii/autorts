using BrainCloud;
using TMPro;
using System.Collections.Generic;
using UnityEngine;
using Steamworks;
using System.Linq;

public class MenuManager : MonoBehaviour
{
    public TMP_Text ratingText;
    public GameObject enableAfterRatingRetrieved;

    private int rating;

    // Start is called once before the first execution of Update after the MonoBehaviour is created
    void Start()
    {
        GetCurrentMMR();
    }

    private void GetCurrentMMR()
    {
        SuccessCallback successCallback = (response, cbObject) =>
        {
            Debug.Log(string.Format("Success | {0}", response));
            Dictionary<string, object> jsonMessage = (Dictionary<string, object>)BrainCloud.JsonFx.Json.JsonReader.Deserialize(response);
            Dictionary<string, object> jsonData = (Dictionary<string, object>)jsonMessage["data"];
            Dictionary<string, object> stats = (Dictionary<string, object>)jsonData["statistics"];
            rating = (int)stats["mmr"];
            ratingText.text = "Your rating: " + rating.ToString();
            enableAfterRatingRetrieved.SetActive(true);
        };
        FailureCallback failureCallback = (status, code, error, cbObject) =>
        {
            Debug.Log(string.Format("Failed | {0}  {1}  {2}", status, code, error));
        };

        NetworkSetup._bc.PlayerStatisticsService.ReadAllUserStats(successCallback, failureCallback);
    }

    // Update is called once per frame
    void Update()
    {
        
    }

    private Dictionary<string, object> MatchmakingAlgo()
    {
        Dictionary<string, object> algo = new ()
        {
            { "strategy", "ranged-absolute" },
            { "alignment", "center" },
            { "ranges", new object[] {100f, 200f, 2000f} }
        };

        return algo;
    }

    public void FindGame()
    {
        string lobbyType = "1v1";
        int maxSteps = 3;
        string[] otherUserCxIds = { };

        Dictionary<string, object> algo = MatchmakingAlgo();

        SuccessCallback successCallback = (response, cbObject) =>
        {
            Debug.Log(string.Format("Success | {0}", response));
        };
        FailureCallback failureCallback = (status, code, error, cbObject) =>
        {
            Debug.Log(string.Format("Failed | {0}  {1}  {2}", status, code, error));
        };

        NetworkSetup._bc.RTTService.RegisterRTTLobbyCallback(OnLobbyCallback);
        NetworkSetup._bc.LobbyService.FindOrCreateLobby(
            lobbyType,
            rating,
            maxSteps,
            algo,
            new Dictionary<string, object>(),
            true,
            new Dictionary<string, object>(),
            null,
            new Dictionary<string, object>(),
            otherUserCxIds,
            successCallback,
            failureCallback,
            null
        );
    }

    private void OnLobbyCallback(string jsonResponse)
    {
        Debug.Log("OnLobbyCallback: " + jsonResponse);
    }
}
