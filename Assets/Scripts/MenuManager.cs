using BrainCloud;
using TMPro;
using System.Collections.Generic;
using UnityEngine;

public class MenuManager : MonoBehaviour
{
    public TMP_Text ratingText;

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
            int rating = (int)stats["mmr"];
            ratingText.text = "Your rating: " + rating.ToString();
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

    public void FindGame()
    {
        string lobbyType = "1v1";
        int rating = 76;
        int maxSteps = 3;
        string algo = "{\"strategy\":\"ranged-absolute\",\"alignment\":\"center\",\"ranges\":[5,7.5,10]}";
        string filterJson = "{\"cheater\":false}";
        string[] otherUserCxIds = { "55555:aaa-bbb-ccc-ddd:asdfjkl" };
        string settings = "{}";
        bool isReady = false;
        string extraJson = "{}";
        string teamCode = "blue";
        SuccessCallback successCallback = (response, cbObject) =>
        {
            Debug.Log(string.Format("Success | {0}", response));
        };
        FailureCallback failureCallback = (status, code, error, cbObject) =>
        {
            Debug.Log(string.Format("Failed | {0}  {1}  {2}", status, code, error));
        };

        //NetworkSetup._bc.LobbyService.FindOrCreateLobby(
        //    lobbyType,
        //    rating,
        //    maxSteps,
        //    algo,
        //    filterJson,
        //    otherUserCxIds,
        //    settings,
        //    isReady,
        //    extraJson,
        //    teamCode,
        //    successCallback,
        //    failureCallback);
    }
}
